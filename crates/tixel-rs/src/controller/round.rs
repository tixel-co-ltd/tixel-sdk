use alloc::{vec, vec::Vec};
use core::future::Future;
use core::mem::DropGuard;
use core::pin::pin;
use core::sync::atomic::Ordering;
use core::task::Poll;
use core::time::Duration;

use bytes::{BufMut, Bytes};
use tixel_rs_core::protocol::{
    ARRAY_PIPELINE_WINDOW, ErrorKind, MAX_PAYLOAD_SIZE, Tag, TixelHeader,
};
use zerocopy::FromBytes;

use super::Controller;
use crate::datagram::Datagram;
use crate::error::{Error, PayloadError};
use crate::instruction::RxFrame;
use crate::transport::Transport;
use crate::udp::{Channel, RECV_BUFFER_BYTES, build_frame};

pub(crate) const ROUND_TTL: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DeviceStats {
    pub sent: u64,
    pub acked: u64,
    pub device_errors: u64,
    pub timeouts: u64,
}

struct Round<I> {
    msg_id: u16,
    outstanding: Vec<usize>,
    replies: Vec<(usize, RxFrame)>,
    windowed: bool,
    keep: bool,
    expires_at: Option<I>,
}

pub(crate) enum Collected {
    Pending,
    Done(Vec<(usize, RxFrame)>),
    Lost,
}

pub(crate) struct Rounds<T: Transport> {
    rounds: Vec<Round<T::Instant>>,
    stats: Vec<DeviceStats>,
}

impl<T: Transport> Rounds<T> {
    pub(crate) fn new(num_units: usize) -> Self {
        Self {
            rounds: Vec::new(),
            stats: alloc::vec![DeviceStats::default(); num_units],
        }
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.rounds.len()
    }

    pub(crate) fn stats(&self) -> Vec<DeviceStats> {
        self.stats.clone()
    }

    pub(crate) fn has_room(&self, exclusive: bool) -> bool {
        let in_window = self
            .rounds
            .iter()
            .filter(|r| r.windowed && !r.outstanding.is_empty())
            .count();
        if exclusive {
            in_window == 0
        } else {
            in_window < ARRAY_PIPELINE_WINDOW
        }
    }

    pub(crate) fn open(
        &mut self,
        msg_id: u16,
        units: Vec<usize>,
        windowed: bool,
        expires_at: T::Instant,
    ) {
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
            keep: true,
            expires_at: Some(expires_at),
        });
    }

    pub(crate) fn is_open(&self, msg_id: u16) -> bool {
        self.rounds.iter().any(|r| r.msg_id == msg_id)
    }

    pub(crate) fn hold(&mut self, msg_id: u16) {
        if let Some(round) = self
            .rounds
            .iter_mut()
            .find(|r| r.msg_id == msg_id && r.keep)
        {
            round.expires_at = None;
        }
    }

    pub(crate) fn abandon(&mut self, msg_id: u16) {
        self.rounds.retain(|r| r.msg_id != msg_id);
    }

    pub(crate) fn record(
        &mut self,
        unit: usize,
        header: &TixelHeader,
        frame: impl FnOnce() -> RxFrame,
    ) {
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
        if round.keep {
            round.replies.push((unit, frame()));
            if round.outstanding.is_empty() {
                round.expires_at = None;
            }
        } else if round.outstanding.is_empty() {
            self.rounds.swap_remove(index);
        }
    }

    pub(crate) fn take(&mut self, msg_id: u16) -> Collected {
        let Some(index) = self
            .rounds
            .iter()
            .position(|r| r.msg_id == msg_id && r.keep)
        else {
            return Collected::Lost;
        };
        if !self.rounds[index].outstanding.is_empty() {
            return Collected::Pending;
        }
        Collected::Done(self.rounds.swap_remove(index).replies)
    }

    pub(crate) fn release(&mut self, msg_id: u16, expires_at: T::Instant) {
        let Some(index) = self
            .rounds
            .iter()
            .position(|r| r.msg_id == msg_id && r.keep)
        else {
            return;
        };
        let round = &mut self.rounds[index];
        round.keep = false;
        round.replies.clear();
        round.expires_at.get_or_insert(expires_at);
        if round.outstanding.is_empty() {
            self.rounds.swap_remove(index);
        }
    }

    pub(crate) fn expire(&mut self, now: T::Instant) {
        let stats = &mut self.stats;
        self.rounds.retain(|round| {
            let expired = round
                .expires_at
                .is_some_and(|at| T::signed_nanos_between(at, now) >= 0);
            if expired && round.windowed {
                for &unit in &round.outstanding {
                    if let Some(stats) = stats.get_mut(unit) {
                        stats.timeouts += 1;
                    }
                }
            }
            !expired
        });
    }

    pub(crate) fn next_expiry(&self) -> Option<T::Instant> {
        self.rounds
            .iter()
            .filter_map(|r| r.expires_at)
            .reduce(|a, b| earlier::<T>(a, b))
    }
}

pub(crate) fn earlier<T: Transport>(a: T::Instant, b: T::Instant) -> T::Instant {
    if T::signed_nanos_between(a, b) >= 0 {
        a
    } else {
        b
    }
}

#[derive(Clone, Copy)]
pub(super) enum Payloads<'a> {
    Broadcast(&'a [u8]),
    PerUnit(&'a [Datagram]),
    Unit(usize, &'a [u8]),
}

impl<T: Transport> Controller<T> {
    pub(super) async fn start_round(&self, tag: Tag, payloads: Payloads<'_>) -> Result<u16, Error> {
        let len = match payloads {
            Payloads::Broadcast(payload) | Payloads::Unit(_, payload) => payload.len(),
            Payloads::PerUnit(datagrams) => datagrams
                .iter()
                .map(|d| d.payload().len())
                .max()
                .unwrap_or(0),
        };
        if len > MAX_PAYLOAD_SIZE {
            return Err(PayloadError::PayloadTooLarge { len }.into());
        }
        let units: Vec<usize> = match payloads {
            Payloads::Unit(unit, _) => vec![unit],
            Payloads::Broadcast(_) | Payloads::PerUnit(_) => (0..self.units.len()).collect(),
        };
        let windowed = tag.is_array_forward();
        let exclusive = tag.is_exclusive();
        let open = |rounds: &mut Rounds<T>| {
            if (windowed || exclusive) && !rounds.has_room(exclusive) {
                return None;
            }
            let msg_id = loop {
                let msg_id = self.msg_id.fetch_add(1, Ordering::Relaxed);
                if !rounds.is_open(msg_id) {
                    break msg_id;
                }
            };
            let expires_at = T::after(self.transport.now(), ROUND_TTL);
            rounds.open(msg_id, units.clone(), windowed, expires_at);
            Some(msg_id)
        };
        let msg_id = self.wait_until(open).await?;
        let mut transmitted = DropGuard::new(false, |transmitted| {
            if transmitted {
                self.release(msg_id);
            } else {
                self.rounds.lock().abandon(msg_id);
            }
        });
        self.transmit(msg_id, tag, payloads, &mut transmitted)
            .await?;
        DropGuard::dismiss(transmitted);
        Ok(msg_id)
    }

    async fn transmit(
        &self,
        msg_id: u16,
        tag: Tag,
        payloads: Payloads<'_>,
        transmitted: &mut bool,
    ) -> Result<(), Error> {
        let frame = |payload: &[u8]| build_frame(msg_id, tag, |buf| buf.put_slice(payload));
        match payloads {
            Payloads::Broadcast(payload) => {
                self.transport
                    .send(self.transport.all_devices_dst(), &frame(payload))
                    .await?;
            }
            Payloads::Unit(unit, payload) => {
                self.transport
                    .send(
                        self.transport.unicast_dst(self.units[unit].addr),
                        &frame(payload),
                    )
                    .await?;
            }
            Payloads::PerUnit(datagrams) => {
                for (entry, datagram) in self.units.iter().zip(datagrams) {
                    let frame = build_frame(msg_id, datagram.tag, |buf| {
                        buf.put_slice(datagram.payload());
                    });
                    self.transport
                        .send(self.transport.unicast_dst(entry.addr), &frame)
                        .await?;
                    *transmitted = true;
                }
            }
        }
        Ok(())
    }

    pub(super) fn release(&self, msg_id: u16) {
        let expires_at = T::after(self.transport.now(), ROUND_TTL);
        self.rounds.lock().release(msg_id, expires_at);
    }

    pub(super) fn drain(&self) -> Result<(), Error> {
        let mut buf = [0; RECV_BUFFER_BYTES];
        let mut rounds = self.rounds.lock();
        while let Some((len, src)) = self.transport.try_recv(&mut buf)? {
            let Some(unit) = self.units.iter().position(|entry| entry.addr == src) else {
                continue;
            };
            let Ok((header, payload)) = TixelHeader::read_from_prefix(&buf[..len]) else {
                continue;
            };
            rounds.record(unit, &header, || RxFrame {
                src_addr: src,
                header,
                payload: Bytes::copy_from_slice(payload),
            });
        }
        rounds.expire(self.transport.now());
        Ok(())
    }

    pub(super) async fn wait_until<R>(
        &self,
        mut ready: impl FnMut(&mut Rounds<T>) -> Option<R>,
    ) -> Result<R, Error> {
        loop {
            self.drain()?;
            let wake_at = {
                let mut rounds = self.rounds.lock();
                if let Some(r) = ready(&mut rounds) {
                    return Ok(r);
                }
                rounds.next_expiry()
            };
            let mut readable = pin!(self.transport.readable_until(wake_at));
            if let Poll::Ready(result) =
                core::future::poll_fn(|cx| Poll::Ready(readable.as_mut().poll(cx))).await
            {
                result?;
                continue;
            }
            self.drain()?;
            if let Some(r) = ready(&mut self.rounds.lock()) {
                return Ok(r);
            }
            readable.await?;
        }
    }
}

#[cfg(test)]
mod tests {
    use bytes::Bytes;

    use crate::commands::{ConfigureFociGeometry, ReleaseFailsafe};
    use crate::instruction::{ArrayClear, ArrayHeartbeat, ArrayInit, Echo};
    use crate::test_support::open_chain;

    use super::*;

    #[tokio::test]
    async fn a_request_returns_one_output_per_unit_in_unit_order() {
        let (controller, _) = open_chain(3).await;

        let echoed = controller
            .send(Echo::new(Bytes::from_static(&[1, 2, 3])))
            .await
            .unwrap();

        assert_eq!(echoed, vec![Bytes::from_static(&[1, 2, 3]); 3]);
        assert_eq!(controller.units()[2].unit_id, 2);
    }

    #[tokio::test]
    async fn a_reply_left_unawaited_past_the_round_ttl_is_lost() {
        let (controller, chain) = open_chain(2).await;
        chain.borrow_mut().silent[1] = true;

        let pending = controller
            .submit(Echo::new(Bytes::from_static(&[1])))
            .await
            .unwrap();
        chain.borrow_mut().now_ns += ROUND_TTL.as_nanos() as u64;

        assert!(matches!(pending.await, Err(Error::Timeout)));
    }

    #[tokio::test]
    async fn a_device_error_names_the_unit_that_returned_it() {
        let (controller, chain) = open_chain(3).await;
        chain.borrow_mut().errors[1] = ErrorKind::Busy;

        let result = controller.device(1).send(Echo::new(Bytes::new())).await;

        assert!(matches!(
            result,
            Err(Error::DeviceError {
                device: 1,
                kind: crate::ErrorKind::Busy,
                ..
            })
        ));
    }

    #[tokio::test]
    async fn a_payload_over_the_datagram_limit_is_rejected_and_the_limit_itself_passes() {
        let (controller, _) = open_chain(1).await;

        let at_limit = Bytes::from(vec![0x5A; MAX_PAYLOAD_SIZE]);
        let echoed = controller.send(Echo::new(at_limit.clone())).await.unwrap();
        assert_eq!(echoed, vec![at_limit]);

        let result = controller
            .send(Echo::new(Bytes::from(vec![0; MAX_PAYLOAD_SIZE + 1])))
            .await;
        assert!(matches!(
            result,
            Err(Error::InvalidPayload(PayloadError::PayloadTooLarge { len })) if len == MAX_PAYLOAD_SIZE + 1
        ));
    }

    #[tokio::test]
    #[should_panic(expected = "device index 1 is out of range for 1 devices")]
    async fn a_device_index_past_the_chain_panics() {
        let (controller, _) = open_chain(1).await;

        let _ = controller.device(1);
    }

    #[tokio::test]
    async fn a_full_window_waits_until_the_unanswered_rounds_expire() {
        let (controller, chain) = open_chain(2).await;
        chain.borrow_mut().silent[1] = true;
        let opened_at = chain.borrow().now_ns;

        for _ in 0..=ARRAY_PIPELINE_WINDOW {
            drop(controller.submit(ArrayHeartbeat).await.unwrap());
        }

        let sent = chain.borrow().sent.clone();
        assert_eq!(
            sent[ARRAY_PIPELINE_WINDOW].1 - opened_at,
            ROUND_TTL.as_nanos() as u64
        );
        let stats = controller.stats();
        assert_eq!(stats[0].sent, ARRAY_PIPELINE_WINDOW as u64 + 1);
        assert_eq!(stats[0].timeouts, 0);
        assert_eq!(stats[1].timeouts, ARRAY_PIPELINE_WINDOW as u64);
    }

    #[tokio::test]
    async fn a_dropped_reply_future_frees_its_slot_after_the_round_ttl() {
        let (controller, chain) = open_chain(1).await;
        chain.borrow_mut().silent[0] = true;
        let opened_at = chain.borrow().now_ns;

        {
            let pending = pin!(controller.submit(ArrayHeartbeat).await.unwrap());
            let mut cx = core::task::Context::from_waker(core::task::Waker::noop());
            assert!(pending.poll(&mut cx).is_pending());
        }
        for _ in 1..ARRAY_PIPELINE_WINDOW {
            drop(controller.submit(ArrayHeartbeat).await.unwrap());
        }
        drop(
            tokio::time::timeout(
                std::time::Duration::from_secs(5),
                controller.submit(ArrayHeartbeat),
            )
            .await
            .expect("the dropped round never left the window")
            .unwrap(),
        );

        let (_, at) = chain.borrow().sent[ARRAY_PIPELINE_WINDOW];
        assert_eq!(at - opened_at, ROUND_TTL.as_nanos() as u64);
        assert_eq!(controller.stats()[0].timeouts, ARRAY_PIPELINE_WINDOW as u64);
    }

    #[tokio::test]
    async fn answered_rounds_leave_the_window_at_once() {
        let (controller, chain) = open_chain(2).await;
        let opened_at = chain.borrow().now_ns;

        for _ in 0..=ARRAY_PIPELINE_WINDOW {
            drop(controller.submit(ArrayHeartbeat).await.unwrap());
        }

        assert!(chain.borrow().sent.iter().all(|&(_, at)| at == opened_at));
    }

    #[tokio::test]
    async fn gateway_commands_do_not_take_a_window_slot() {
        let (controller, chain) = open_chain(1).await;
        chain.borrow_mut().silent[0] = true;
        let opened_at = chain.borrow().now_ns;

        for _ in 0..=ARRAY_PIPELINE_WINDOW {
            drop(controller.submit(Echo::new(Bytes::new())).await.unwrap());
        }

        assert!(chain.borrow().sent.iter().all(|&(_, at)| at == opened_at));
        assert_eq!(controller.stats()[0].sent, 0);
    }

    #[tokio::test]
    async fn an_exclusive_round_waits_for_the_window_to_drain() {
        let (controller, chain) = open_chain(1).await;
        chain.borrow_mut().unanswered_frames = 1;
        let opened_at = chain.borrow().now_ns;

        drop(controller.submit(ArrayHeartbeat).await.unwrap());
        controller.send(ArrayInit).await.unwrap();

        let (tag, at) = chain.borrow().sent[1];
        assert_eq!(
            (tag, at - opened_at),
            (Tag::ArrayInit, ROUND_TTL.as_nanos() as u64)
        );
    }

    #[tokio::test]
    async fn a_reply_is_awaited_without_a_deadline_until_the_future_is_dropped() {
        let (controller, chain) = open_chain(1).await;
        chain.borrow_mut().silent[0] = true;
        {
            let mut pending = pin!(controller.submit(ReleaseFailsafe).await.unwrap());
            let polled = core::future::poll_fn(|cx| Poll::Ready(pending.as_mut().poll(cx))).await;
            assert!(polled.is_pending());
            assert_eq!(controller.rounds.lock().next_expiry(), None);
        }
        let dropped_at = chain.borrow().now_ns;
        assert_eq!(
            controller.rounds.lock().next_expiry(),
            Some(dropped_at + ROUND_TTL.as_nanos() as u64)
        );
    }

    #[tokio::test]
    async fn a_per_device_frame_padded_with_nops_takes_a_window_slot() {
        let (controller, chain) = open_chain(2).await;
        chain.borrow_mut().unanswered_frames = 2 * ARRAY_PIPELINE_WINDOW;
        let opened_at = chain.borrow().now_ns;
        let bank = |dev: &crate::Device| {
            (dev.idx() == 1).then_some(crate::commands::ActivateModulationBank {
                bank: tixel_rs_core::value::ModulationBank::B0,
                transition_mode: tixel_rs_core::value::TransitionMode::Immediate,
            })
        };

        for _ in 0..=ARRAY_PIPELINE_WINDOW {
            drop(
                controller
                    .submit(crate::commands::each(bank))
                    .await
                    .unwrap(),
            );
        }

        let sent = chain.borrow().sent.clone();
        assert_eq!(sent[0].0, Tag::Echo);
        assert_eq!(sent.len(), 2 * (ARRAY_PIPELINE_WINDOW + 1));
        assert_eq!(
            sent[2 * ARRAY_PIPELINE_WINDOW].1 - opened_at,
            ROUND_TTL.as_nanos() as u64
        );
    }

    #[tokio::test]
    async fn replies_are_counted_per_unit() {
        let (controller, chain) = open_chain(2).await;
        chain.borrow_mut().errors[1] = ErrorKind::UartTimeout;

        drop(controller.submit(ArrayHeartbeat).await.unwrap());
        drop(controller.submit(ArrayHeartbeat).await.unwrap());

        let stats = controller.stats();
        assert_eq!((stats[0].sent, stats[0].acked), (2, 2));
        assert_eq!(stats[0].device_errors, 0);
        assert_eq!((stats[1].acked, stats[1].device_errors), (0, 2));
    }

    #[tokio::test]
    async fn replies_in_flight_each_report_their_own_result() {
        let (controller, chain) = open_chain(2).await;
        chain.borrow_mut().failing_tag = Some((Tag::ArrayClear, ErrorKind::Busy));

        let first = controller.submit(ArrayClear).await.unwrap();
        let second = controller
            .submit(Echo::new(Bytes::from_static(&[7])))
            .await
            .unwrap();

        assert_eq!(second.await.unwrap(), vec![Bytes::from_static(&[7]); 2]);
        assert!(matches!(
            first.await,
            Err(Error::DeviceError { device: 0, .. })
        ));
    }

    #[tokio::test]
    async fn a_msg_id_still_waiting_for_a_reply_is_skipped_when_the_counter_wraps() {
        let (controller, chain) = open_chain(1).await;
        chain.borrow_mut().silent[0] = true;
        let stuck = controller
            .start_round(Tag::ArrayHeartbeat, Payloads::Broadcast(&[]))
            .await
            .unwrap();
        chain.borrow_mut().silent[0] = false;

        for _ in 0..u16::MAX {
            let msg_id = controller
                .start_round(Tag::Echo, Payloads::Broadcast(&[]))
                .await
                .unwrap();
            controller.release(msg_id);
        }
        let next = controller
            .start_round(Tag::ArrayHeartbeat, Payloads::Broadcast(&[]))
            .await
            .unwrap();

        assert_eq!(next, stuck.wrapping_add(1));
    }

    #[tokio::test]
    async fn a_gateway_exclusive_round_waits_for_the_window_to_drain() {
        let (controller, chain) = open_chain(1).await;
        chain.borrow_mut().unanswered_frames = 1;
        let opened_at = chain.borrow().now_ns;

        drop(controller.submit(ArrayHeartbeat).await.unwrap());
        controller.send(ReleaseFailsafe).await.unwrap();

        let (tag, at) = chain.borrow().sent[1];
        assert_eq!(
            (tag, at - opened_at),
            (Tag::ReleaseFailsafe, ROUND_TTL.as_nanos() as u64)
        );
    }

    #[tokio::test]
    async fn a_frame_dropped_after_reaching_some_units_keeps_its_slot_until_the_round_ttl() {
        let (controller, chain) = open_chain(2).await;
        let opened_at = chain.borrow().now_ns;
        chain.borrow_mut().sends_before_stall = Some(1);

        {
            let send = pin!(controller.submit(ConfigureFociGeometry));
            let mut cx = core::task::Context::from_waker(core::task::Waker::noop());
            assert!(send.poll(&mut cx).is_pending());
        }
        chain.borrow_mut().sends_before_stall = None;

        assert!(!controller.rounds.lock().has_room(true));
        assert_eq!(
            controller.rounds.lock().next_expiry(),
            Some(opened_at + ROUND_TTL.as_nanos() as u64)
        );
    }

    #[tokio::test]
    async fn a_frame_dropped_before_reaching_any_unit_frees_its_slot_at_once() {
        let (controller, chain) = open_chain(2).await;
        chain.borrow_mut().sends_before_stall = Some(0);

        {
            let send = pin!(controller.submit(ConfigureFociGeometry));
            let mut cx = core::task::Context::from_waker(core::task::Waker::noop());
            assert!(send.poll(&mut cx).is_pending());
        }

        assert!(controller.rounds.lock().has_room(true));
    }
}
