use std::future::poll_fn;
use std::net::Ipv6Addr;
use std::pin::pin;
use std::task::Poll;
use std::time::Duration;

use bytes::{BufMut, Bytes};
use tixel_firmware_protocol::gateway::{Tag, TixelHeader};
use tokio::sync::{mpsc, oneshot};
use zerocopy::FromBytes;

use crate::error::Error;
use crate::transport::{RECV_BUFFER_BYTES, Transport, TransportExt, build_frame};
use crate::udp::NetworkError;

const MAX_IN_FLIGHT: usize = 8;
const MIN_HEARTBEAT_PERIOD: Duration = Duration::from_millis(1);

pub struct Connection<T: Transport> {
    transport: T,
    units: Vec<Ipv6Addr>,
    inbox: mpsc::Receiver<Message>,
    table: Table,
}

impl<T: Transport> Connection<T> {
    pub(super) fn new(
        transport: T,
        units: Vec<Ipv6Addr>,
        inbox: mpsc::Receiver<Message>,
        msg_id: u16,
    ) -> Self {
        let table = Table {
            rounds: Vec::new(),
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
            table.rounds.retain(|r| !r.reply.is_closed());
            while table.rounds.len() < MAX_IN_FLIGHT
                && let Some(message) = held.take().or_else(|| inbox.try_recv().ok())
            {
                if message.reply.is_closed() {
                    continue;
                }
                let Message {
                    tag,
                    payload,
                    reply,
                } = message;
                let msg_id = table.next_msg_id();

                let frame =
                    |tag, payload: &[u8]| build_frame(msg_id, tag, |buf| buf.put_slice(payload));
                let result = match &payload {
                    Payload::Broadcast(payload) => {
                        transport
                            .send(transport.all_devices_dst(), &frame(tag, payload))
                            .await
                    }
                    Payload::Unicast(payloads) => {
                        let mut result = Ok(());
                        for (unit, payload) in payloads {
                            let dst = transport.unicast_dst(units[*unit]);
                            result = transport.send(dst, &frame(tag, payload)).await;
                            if result.is_err() {
                                break;
                            }
                        }
                        result
                    }
                };
                match result {
                    Ok(()) => {
                        let targets = match payload {
                            Payload::Unicast(payloads) => {
                                payloads.iter().map(|&(unit, _)| unit).collect()
                            }
                            Payload::Broadcast(_) => (0..units.len()).collect(),
                        };
                        table.open(msg_id, targets, reply);
                    }
                    Err(e) => {
                        let _ = reply.send(Err(e.into()));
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
                    if table.rounds.len() < MAX_IN_FLIGHT {
                        return inbox.poll_recv(cx).map(Event::Message);
                    }
                    if table
                        .rounds
                        .iter_mut()
                        .any(|r| r.reply.poll_closed(cx).is_ready())
                    {
                        return Poll::Ready(Event::Abandoned);
                    }
                    Poll::Pending
                })
                .await
            };
            match event {
                Event::Beat => {
                    let frame = build_frame(table.next_msg_id(), Tag::Heartbeat, |_| {});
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

pub(super) type Replies = Result<Vec<(usize, Bytes)>, Error>;

pub(crate) enum Payload {
    Broadcast(Bytes),
    Unicast(Vec<(usize, Bytes)>),
}

pub(super) struct Message {
    pub(super) tag: Tag,
    pub(super) payload: Payload,
    pub(super) reply: oneshot::Sender<Replies>,
}

struct Round {
    msg_id: u16,
    outstanding: Vec<usize>,
    replies: Vec<(usize, Bytes)>,
    reply: oneshot::Sender<Replies>,
}

struct Table {
    rounds: Vec<Round>,
    msg_id: u16,
}

impl Table {
    fn next_msg_id(&mut self) -> u16 {
        loop {
            let msg_id = self.msg_id;
            self.msg_id = msg_id.wrapping_add(1);
            if !self.rounds.iter().any(|r| r.msg_id == msg_id) {
                return msg_id;
            }
        }
    }

    fn open(&mut self, msg_id: u16, units: Vec<usize>, reply: oneshot::Sender<Replies>) {
        self.rounds.push(Round {
            msg_id,
            outstanding: units,
            replies: Vec::new(),
            reply,
        });
    }

    fn receive(&mut self, units: &[Ipv6Addr], datagram: &[u8], src: Ipv6Addr) {
        let Some(unit) = units.iter().position(|&addr| addr == src) else {
            return;
        };
        let Ok((header, _)) = TixelHeader::read_from_prefix(datagram) else {
            return;
        };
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
        round.replies.push((unit, Bytes::copy_from_slice(datagram)));
        if round.outstanding.is_empty() {
            let round = self.rounds.swap_remove(index);
            let _ = round.reply.send(Ok(round.replies));
        }
    }
}

enum Event {
    Beat,
    Received(Result<(usize, Ipv6Addr), NetworkError>),
    Abandoned,
    Message(Option<Message>),
}
