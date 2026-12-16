use std::future::poll_fn;
use std::net::Ipv6Addr;
use std::pin::pin;
use std::task::{Context, Poll};
use std::time::Duration;

use bytes::{BufMut, Bytes};
use tixel_rs_core::protocol::{ARRAY_PIPELINE_WINDOW, ErrorKind, Tag, TixelHeader};
use tokio::sync::{mpsc, oneshot};
use zerocopy::FromBytes;

use crate::datagram::Datagram;
use crate::error::Error;
use crate::instruction::RxFrame;
use crate::transport::Transport;
use crate::udp::{Channel, RECV_BUFFER_BYTES, UdpError, build_frame};

const MIN_HEARTBEAT_PERIOD: Duration = Duration::from_millis(1);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DeviceStats {
    pub sent: u64,
    pub acked: u64,
    pub device_errors: u64,
}

pub(super) type Replies = Result<Vec<(usize, RxFrame)>, Error>;

pub(super) enum Payloads {
    Broadcast(Bytes),
    PerUnit(Vec<Datagram>),
    Unit(usize, Bytes),
}

impl Payloads {
    pub(super) fn max_len(&self) -> usize {
        match self {
            Self::Broadcast(payload) | Self::Unit(_, payload) => payload.len(),
            Self::PerUnit(datagrams) => datagrams
                .iter()
                .map(|d| d.payload().len())
                .max()
                .unwrap_or(0),
        }
    }

    fn units(&self, num_units: usize) -> Vec<usize> {
        match self {
            Self::Unit(unit, _) => vec![*unit],
            Self::Broadcast(_) | Self::PerUnit(_) => (0..num_units).collect(),
        }
    }
}

pub(super) enum Message {
    Round {
        tag: Tag,
        payloads: Payloads,
        reply: oneshot::Sender<Replies>,
    },
    Stats(oneshot::Sender<Vec<DeviceStats>>),
}

struct Round {
    msg_id: u16,
    outstanding: Vec<usize>,
    replies: Vec<(usize, RxFrame)>,
    windowed: bool,
    reply: oneshot::Sender<Replies>,
}

struct Table {
    rounds: Vec<Round>,
    stats: Vec<DeviceStats>,
    msg_id: u16,
}

impl Table {
    fn fits(&self, tag: Tag) -> bool {
        let in_window = self.rounds.iter().filter(|r| r.windowed).count();
        if tag.is_exclusive() {
            in_window == 0
        } else {
            !tag.is_array_forward() || in_window < ARRAY_PIPELINE_WINDOW
        }
    }

    fn next_msg_id(&mut self) -> u16 {
        loop {
            let msg_id = self.msg_id;
            self.msg_id = msg_id.wrapping_add(1);
            if !self.rounds.iter().any(|r| r.msg_id == msg_id) {
                return msg_id;
            }
        }
    }

    fn open(&mut self, msg_id: u16, tag: Tag, units: Vec<usize>, reply: oneshot::Sender<Replies>) {
        let windowed = tag.is_array_forward();
        if windowed {
            for &unit in &units {
                if let Some(stats) = self.stats.get_mut(unit) {
                    stats.sent += 1;
                }
            }
        }
        self.rounds.push(Round {
            msg_id,
            outstanding: units,
            replies: Vec::new(),
            windowed,
            reply,
        });
    }

    fn sweep(&mut self) {
        self.rounds.retain(|r| !r.reply.is_closed());
    }

    fn poll_abandoned(&mut self, cx: &mut Context<'_>) -> Poll<()> {
        if self
            .rounds
            .iter_mut()
            .filter(|r| r.windowed)
            .any(|r| r.reply.poll_closed(cx).is_ready())
        {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    }

    fn receive(&mut self, units: &[Ipv6Addr], datagram: &[u8], src: Ipv6Addr) {
        let Some(unit) = units.iter().position(|&addr| addr == src) else {
            return;
        };
        let Ok((header, payload)) = TixelHeader::read_from_prefix(datagram) else {
            return;
        };
        if let Some(stats) = self.stats.get_mut(unit) {
            if header.error() == ErrorKind::NoError {
                stats.acked += 1;
            } else {
                stats.device_errors += 1;
            }
        }
        let msg_id = header.msg_id();
        let Some(index) = self
            .rounds
            .iter()
            .position(|r| r.msg_id == msg_id && r.outstanding.contains(&unit))
        else {
            return;
        };
        let round = &mut self.rounds[index];
        round.outstanding.retain(|&u| u != unit);
        round.replies.push((
            unit,
            RxFrame {
                src_addr: src,
                header,
                payload: Bytes::copy_from_slice(payload),
            },
        ));
        if round.outstanding.is_empty() {
            let round = self.rounds.swap_remove(index);
            let _ = round.reply.send(Ok(round.replies));
        }
    }
}

enum Event {
    Beat,
    Received(Result<(usize, Ipv6Addr), UdpError>),
    Abandoned,
    Message(Option<Message>),
}

pub struct Receiver<T: Transport> {
    transport: T,
    units: Vec<Ipv6Addr>,
    inbox: mpsc::Receiver<Message>,
    table: Table,
}

impl<T: Transport> Receiver<T> {
    pub(super) fn new(
        transport: T,
        units: Vec<Ipv6Addr>,
        inbox: mpsc::Receiver<Message>,
        msg_id: u16,
    ) -> Self {
        let table = Table {
            rounds: Vec::new(),
            stats: vec![DeviceStats::default(); units.len()],
            msg_id,
        };
        Self {
            transport,
            units,
            inbox,
            table,
        }
    }

    pub async fn run(self, heartbeat: Option<Duration>) {
        let Self {
            transport,
            units,
            mut inbox,
            mut table,
        } = self;
        let transport = &transport;
        let period = heartbeat.map(|period| period.max(MIN_HEARTBEAT_PERIOD));
        let mut beat = pin!(period.map(|_| transport.sleep_until(transport.now())));
        let mut held = None;
        let mut buf = [0; RECV_BUFFER_BYTES];
        loop {
            table.sweep();
            while let Some(message) = held.take().or_else(|| inbox.try_recv().ok()) {
                match message {
                    Message::Round { tag, .. } if !table.fits(tag) => {
                        held = Some(message);
                        break;
                    }
                    Message::Round {
                        tag,
                        payloads,
                        reply,
                    } => {
                        let msg_id = table.next_msg_id();
                        match transmit(transport, &units, msg_id, tag, &payloads).await {
                            Ok(()) => table.open(msg_id, tag, payloads.units(units.len()), reply),
                            Err(e) => {
                                let _ = reply.send(Err(e));
                            }
                        }
                    }
                    Message::Stats(reply) => {
                        let _ = reply.send(table.stats.clone());
                    }
                }
            }
            let event = {
                let mut recv = pin!(transport.recv(&mut buf));
                poll_fn(|cx| {
                    if let Some(beat) = beat.as_mut().as_pin_mut()
                        && beat.poll(cx).is_ready()
                    {
                        return Poll::Ready(Event::Beat);
                    }
                    if let Poll::Ready(received) = recv.as_mut().poll(cx) {
                        return Poll::Ready(Event::Received(received));
                    }
                    if held.is_some() {
                        table.poll_abandoned(cx).map(|()| Event::Abandoned)
                    } else {
                        inbox.poll_recv(cx).map(Event::Message)
                    }
                })
                .await
            };
            match event {
                Event::Beat => {
                    let frame = build_frame(table.next_msg_id(), Tag::ReadFirmwareVersion, |_| {});
                    if let Err(e) = transport.send(transport.all_devices_dst(), &frame).await {
                        tracing::warn!("sending a heartbeat failed: {e}");
                    }
                    beat.set(period.map(|period| transport.sleep_until(transport.now() + period)));
                }
                Event::Received(Ok((len, src))) => table.receive(&units, &buf[..len], src),
                Event::Received(Err(e)) => tracing::warn!("receiving a reply failed: {e}"),
                Event::Abandoned => {}
                Event::Message(None) => return,
                Event::Message(Some(message)) => held = Some(message),
            }
        }
    }
}

async fn transmit<T: Transport>(
    transport: &T,
    units: &[Ipv6Addr],
    msg_id: u16,
    tag: Tag,
    payloads: &Payloads,
) -> Result<(), Error> {
    let frame = |tag, payload: &[u8]| build_frame(msg_id, tag, |buf| buf.put_slice(payload));
    match payloads {
        Payloads::Broadcast(payload) => {
            transport
                .send(transport.all_devices_dst(), &frame(tag, payload))
                .await?;
        }
        Payloads::Unit(unit, payload) => {
            transport
                .send(transport.unicast_dst(units[*unit]), &frame(tag, payload))
                .await?;
        }
        Payloads::PerUnit(datagrams) => {
            for (&addr, datagram) in units.iter().zip(datagrams) {
                transport
                    .send(
                        transport.unicast_dst(addr),
                        &frame(datagram.tag, datagram.payload()),
                    )
                    .await?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_msg_id_still_waiting_for_a_reply_is_skipped_when_the_counter_wraps() {
        let mut table = Table {
            rounds: Vec::new(),
            stats: vec![DeviceStats::default()],
            msg_id: u16::MAX,
        };
        let (reply, _replies) = oneshot::channel();
        table.open(u16::MAX, Tag::ArrayHeartbeat, vec![0], reply);
        table.msg_id = u16::MAX;

        assert_eq!(table.next_msg_id(), 0);
    }
}
