use alloc::{vec, vec::Vec};
use core::future::Future;
use core::pin::pin;
use core::sync::atomic::Ordering;
use core::task::Poll;
use core::time::Duration;

use bytes::{BufMut, Bytes, BytesMut};
use tixel_rs_core::protocol::{MAX_PAYLOAD_SIZE, Tag, TixelHeader};
use zerocopy::FromBytes;

use super::inflight::{Collected, ROUND_TTL, Rounds, earlier};
use super::{Controller, NO_DEADLINE};
use crate::datagram::Datagram;
use crate::error::{Error, PayloadError, convert_hal};
use crate::instruction::{Instruction, Response as InstructionResponse, RxFrame};
use crate::transport::Transport;
use crate::udp::{Channel, RECV_BUFFER_BYTES, build_frame};

#[derive(Clone, Copy)]
pub(super) enum Payloads<'a> {
    Broadcast(&'a [u8]),
    PerUnit(&'a [Datagram]),
    Unit(usize, &'a [u8]),
}

struct Release<'a, T: Transport> {
    controller: &'a Controller<T>,
    msg_id: u16,
}

impl<T: Transport> Drop for Release<'_, T> {
    fn drop(&mut self) {
        let expires_at = T::after(self.controller.transport.now(), ROUND_TTL);
        self.controller
            .rounds
            .lock()
            .release(self.msg_id, expires_at);
    }
}

struct Abandon<'a, T: Transport> {
    controller: &'a Controller<T>,
    msg_id: Option<u16>,
    transmitted: bool,
}

impl<T: Transport> Drop for Abandon<'_, T> {
    fn drop(&mut self) {
        let Some(msg_id) = self.msg_id else {
            return;
        };
        if self.transmitted {
            drop(Release {
                controller: self.controller,
                msg_id,
            });
        } else {
            self.controller.rounds.lock().abandon(msg_id);
        }
    }
}

impl<T: Transport> Controller<T> {
    #[doc(hidden)]
    pub async fn request<I: Instruction>(
        &self,
        instruction: I,
        timeout: Duration,
    ) -> Result<Vec<<I::Response as InstructionResponse>::Output>, Error> {
        let payload = serialize(&instruction);
        let msg_id = self
            .start_round(I::tag(), Payloads::Broadcast(&payload), true, timeout)
            .await?;
        self.collect_round(msg_id, timeout)
            .await?
            .into_iter()
            .map(|(unit, frame)| {
                instruction
                    .create_response()
                    .deserialize(frame)
                    .map_err(|e| convert_hal(unit, e))
            })
            .collect()
    }

    #[doc(hidden)]
    pub async fn request_to<I: Instruction>(
        &self,
        unit: usize,
        instruction: I,
        timeout: Duration,
    ) -> Result<<I::Response as InstructionResponse>::Output, Error> {
        let payload = serialize(&instruction);
        let msg_id = self
            .start_round(I::tag(), Payloads::Unit(unit, &payload), true, timeout)
            .await?;
        let (_, frame) = self
            .collect_round(msg_id, timeout)
            .await?
            .pop()
            .ok_or(Error::Timeout)?;
        instruction
            .create_response()
            .deserialize(frame)
            .map_err(|e| convert_hal(unit, e))
    }

    #[doc(hidden)]
    pub async fn dispatch<I: Instruction>(&self, instruction: I) -> Result<u16, Error> {
        let payload = serialize(&instruction);
        self.start_round(I::tag(), Payloads::Broadcast(&payload), false, NO_DEADLINE)
            .await
    }

    pub(super) async fn start_round(
        &self,
        tag: Tag,
        payloads: Payloads<'_>,
        keep: bool,
        timeout: Duration,
    ) -> Result<u16, Error> {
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
            Payloads::Unit(unit, _) if unit >= self.units.len() => {
                return Err(Error::InvalidDeviceIndex(unit));
            }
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
            if windowed || keep {
                let expires_at = Some(T::after(self.transport.now(), timeout.max(ROUND_TTL)));
                rounds.open(msg_id, units.clone(), windowed, keep, expires_at);
            }
            Some(msg_id)
        };
        let msg_id = match self.wait_until(None, open).await? {
            Some(msg_id) => msg_id,
            None => unreachable!("waiting without a deadline only ends with a msg_id"),
        };
        let mut abandon = Abandon {
            controller: self,
            msg_id: Some(msg_id),
            transmitted: false,
        };
        self.transmit(msg_id, tag, payloads, &mut abandon.transmitted)
            .await?;
        abandon.msg_id = None;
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

    pub(super) async fn collect_round(
        &self,
        msg_id: u16,
        timeout: Duration,
    ) -> Result<Vec<(usize, RxFrame)>, Error> {
        let _release = Release {
            controller: self,
            msg_id,
        };
        if timeout.is_zero() {
            self.rounds.lock().hold(msg_id);
        }
        let deadline = (!timeout.is_zero()).then(|| T::after(self.transport.now(), timeout));
        let collected = self
            .wait_until(deadline, |rounds| match rounds.take(msg_id) {
                Collected::Pending => None,
                Collected::Done(replies) => Some(Ok(replies)),
                Collected::Lost => Some(Err(Error::Timeout)),
            })
            .await?;
        collected.unwrap_or(Err(Error::Timeout))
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

    async fn wait_until<R>(
        &self,
        deadline: Option<T::Instant>,
        mut ready: impl FnMut(&mut Rounds<T>) -> Option<R>,
    ) -> Result<Option<R>, Error> {
        loop {
            self.drain()?;
            let wake_at = {
                let mut rounds = self.rounds.lock();
                if let Some(r) = ready(&mut rounds) {
                    return Ok(Some(r));
                }
                if deadline.is_some_and(|deadline| {
                    T::signed_nanos_between(deadline, self.transport.now()) >= 0
                }) {
                    return Ok(None);
                }
                match (deadline, rounds.next_expiry()) {
                    (Some(a), Some(b)) => Some(earlier::<T>(a, b)),
                    (a, b) => a.or(b),
                }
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
                return Ok(Some(r));
            }
            readable.await?;
        }
    }
}

fn serialize<I: Instruction>(instruction: &I) -> BytesMut {
    let mut payload = BytesMut::new();
    instruction.serialize(&mut payload);
    payload
}

#[cfg(test)]
mod tests {
    use bytes::Bytes;
    use tixel_rs_core::protocol::{ARRAY_PIPELINE_WINDOW, ErrorKind};

    use crate::controller::InflightFrames;
    use crate::instruction::{ArrayHeartbeat, ArrayInit, Echo};
    use crate::test_support::open_chain;

    use super::*;

    const TIMEOUT: Duration = Duration::from_millis(100);

    #[tokio::test]
    async fn a_request_returns_one_output_per_unit_in_unit_order() {
        let (controller, _) = open_chain(3).await;

        let echoed = controller
            .request(Echo::new(Bytes::from_static(&[1, 2, 3])), TIMEOUT)
            .await
            .unwrap();

        assert_eq!(echoed, vec![Bytes::from_static(&[1, 2, 3]); 3]);
        assert_eq!(controller.units()[2].unit_id, 2);
    }

    #[tokio::test]
    async fn a_silent_unit_times_the_request_out_at_its_deadline() {
        let (controller, chain) = open_chain(2).await;
        chain.borrow_mut().silent[1] = true;
        let sent_at = chain.borrow().now_ns;

        let result = controller
            .request(Echo::new(Bytes::from_static(&[1])), TIMEOUT)
            .await;

        assert!(matches!(result, Err(Error::Timeout)));
        assert_eq!(chain.borrow().now_ns - sent_at, TIMEOUT.as_nanos() as u64);
    }

    #[tokio::test]
    async fn a_device_error_names_the_unit_that_returned_it() {
        let (controller, chain) = open_chain(3).await;
        chain.borrow_mut().errors[1] = ErrorKind::Busy;

        let result = controller
            .request_to(1, Echo::new(Bytes::new()), TIMEOUT)
            .await;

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
        let echoed = controller
            .request(Echo::new(at_limit.clone()), TIMEOUT)
            .await
            .unwrap();
        assert_eq!(echoed, vec![at_limit]);

        let result = controller
            .request(
                Echo::new(Bytes::from(vec![0; MAX_PAYLOAD_SIZE + 1])),
                TIMEOUT,
            )
            .await;
        assert!(matches!(
            result,
            Err(Error::InvalidPayload(PayloadError::PayloadTooLarge { len })) if len == MAX_PAYLOAD_SIZE + 1
        ));
    }

    #[tokio::test]
    async fn a_unit_index_past_the_chain_is_rejected() {
        let (controller, _) = open_chain(1).await;

        let result = controller
            .request_to(1, Echo::new(Bytes::new()), TIMEOUT)
            .await;

        assert!(matches!(result, Err(Error::InvalidDeviceIndex(1))));
    }

    #[tokio::test]
    async fn a_full_window_waits_until_the_unanswered_rounds_expire() {
        let (controller, chain) = open_chain(2).await;
        chain.borrow_mut().silent[1] = true;
        let opened_at = chain.borrow().now_ns;

        for _ in 0..=ARRAY_PIPELINE_WINDOW {
            controller.dispatch(ArrayHeartbeat).await.unwrap();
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
    async fn a_dropped_request_without_a_timeout_frees_its_slot_after_the_round_ttl() {
        let (controller, chain) = open_chain(1).await;
        chain.borrow_mut().silent[0] = true;
        let opened_at = chain.borrow().now_ns;

        {
            let request = pin!(controller.request(ArrayHeartbeat, Duration::ZERO));
            let mut cx = core::task::Context::from_waker(core::task::Waker::noop());
            assert!(request.poll(&mut cx).is_pending());
        }
        for _ in 1..ARRAY_PIPELINE_WINDOW {
            controller.dispatch(ArrayHeartbeat).await.unwrap();
        }
        tokio::time::timeout(
            std::time::Duration::from_secs(5),
            controller.dispatch(ArrayHeartbeat),
        )
        .await
        .expect("the dropped round never left the window")
        .unwrap();

        let (_, at) = chain.borrow().sent[ARRAY_PIPELINE_WINDOW];
        assert_eq!(at - opened_at, ROUND_TTL.as_nanos() as u64);
        assert_eq!(controller.stats()[0].timeouts, ARRAY_PIPELINE_WINDOW as u64);
    }

    #[tokio::test]
    async fn answered_rounds_leave_the_window_at_once() {
        let (controller, chain) = open_chain(2).await;
        let opened_at = chain.borrow().now_ns;

        for _ in 0..=ARRAY_PIPELINE_WINDOW {
            controller.dispatch(ArrayHeartbeat).await.unwrap();
        }

        assert!(chain.borrow().sent.iter().all(|&(_, at)| at == opened_at));
    }

    #[tokio::test]
    async fn gateway_commands_do_not_take_a_window_slot() {
        let (controller, chain) = open_chain(1).await;
        chain.borrow_mut().silent[0] = true;
        let opened_at = chain.borrow().now_ns;

        for _ in 0..=ARRAY_PIPELINE_WINDOW {
            controller.dispatch(Echo::new(Bytes::new())).await.unwrap();
        }

        assert!(chain.borrow().sent.iter().all(|&(_, at)| at == opened_at));
        assert_eq!(controller.stats()[0].sent, 0);
    }

    #[tokio::test]
    async fn an_exclusive_round_waits_for_the_window_to_drain() {
        let (controller, chain) = open_chain(1).await;
        chain.borrow_mut().unanswered_frames = 1;
        let opened_at = chain.borrow().now_ns;

        controller.dispatch(ArrayHeartbeat).await.unwrap();
        controller.request(ArrayInit, TIMEOUT).await.unwrap();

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
            let mut send = pin!(controller.send(crate::commands::ReleaseFailsafe));
            let polled = core::future::poll_fn(|cx| Poll::Ready(send.as_mut().poll(cx))).await;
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
        let frames = crate::Frames::encode(
            controller.geometry(),
            crate::commands::each(|dev: &crate::Device| {
                (dev.idx() == 1).then_some(crate::commands::ActivateModulationBank {
                    bank: tixel_rs_core::value::ModulationBank::B0,
                    transition_mode: tixel_rs_core::value::TransitionMode::Immediate,
                })
            }),
        )
        .unwrap();
        let frame = frames.frame(0).unwrap();
        assert_eq!(frame.datagrams()[0].tag, Tag::Echo);

        for _ in 0..=ARRAY_PIPELINE_WINDOW {
            controller.send_frame(frame).await.unwrap();
        }

        let sent = chain.borrow().sent.clone();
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

        controller.dispatch(ArrayHeartbeat).await.unwrap();
        controller.dispatch(ArrayHeartbeat).await.unwrap();

        let stats = controller.stats();
        assert_eq!((stats[0].sent, stats[0].acked), (2, 2));
        assert_eq!(stats[0].device_errors, 0);
        assert_eq!((stats[1].acked, stats[1].device_errors), (0, 2));
    }

    #[tokio::test]
    async fn frames_in_flight_are_collected_in_the_order_they_were_sent() {
        let (controller, chain) = open_chain(2).await;
        chain.borrow_mut().errors[0] = ErrorKind::Busy;
        let frames = crate::Frames::encode(
            controller.geometry(),
            crate::commands::ConfigureFociGeometry,
        )
        .unwrap();
        let mut inflight = InflightFrames::default();
        for _ in 0..2 {
            inflight.push(
                controller
                    .send_frame(frames.frame(0).unwrap())
                    .await
                    .unwrap(),
            );
        }

        let first = inflight.collect_oldest(&controller).await.unwrap().unwrap();

        assert!(matches!(
            first.check(),
            Err(Error::DeviceError { device: 0, .. })
        ));
        assert!(first.results()[1].is_ok());
        assert_eq!(inflight.len(), 1);
        assert!(
            inflight
                .collect_oldest(&controller)
                .await
                .unwrap()
                .is_some()
        );
        assert!(
            inflight
                .collect_oldest(&controller)
                .await
                .unwrap()
                .is_none()
        );
    }

    #[tokio::test]
    async fn a_msg_id_still_waiting_for_a_reply_is_skipped_when_the_counter_wraps() {
        let (controller, chain) = open_chain(1).await;
        chain.borrow_mut().silent[0] = true;
        let stuck = controller.dispatch(ArrayHeartbeat).await.unwrap();
        chain.borrow_mut().silent[0] = false;

        for _ in 0..u16::MAX {
            controller.dispatch(Echo::new(Bytes::new())).await.unwrap();
        }
        let next = controller.dispatch(ArrayHeartbeat).await.unwrap();

        assert_eq!(next, stuck.wrapping_add(1));
    }

    #[tokio::test]
    async fn a_gateway_exclusive_round_waits_for_the_window_to_drain() {
        let (controller, chain) = open_chain(1).await;
        chain.borrow_mut().unanswered_frames = 1;
        let opened_at = chain.borrow().now_ns;

        controller.dispatch(ArrayHeartbeat).await.unwrap();
        controller
            .send(crate::commands::ReleaseFailsafe)
            .await
            .unwrap();

        let (tag, at) = chain.borrow().sent[1];
        assert_eq!(
            (tag, at - opened_at),
            (Tag::ReleaseFailsafe, ROUND_TTL.as_nanos() as u64)
        );
    }

    #[tokio::test]
    async fn a_frame_dropped_after_reaching_some_units_keeps_its_slot_until_the_round_ttl() {
        let (controller, chain) = open_chain(2).await;
        let frames = crate::Frames::encode(
            controller.geometry(),
            crate::commands::ConfigureFociGeometry,
        )
        .unwrap();
        let opened_at = chain.borrow().now_ns;
        chain.borrow_mut().sends_before_stall = Some(1);

        {
            let send = pin!(controller.send_frame(frames.frame(0).unwrap()));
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
        let frames = crate::Frames::encode(
            controller.geometry(),
            crate::commands::ConfigureFociGeometry,
        )
        .unwrap();
        chain.borrow_mut().sends_before_stall = Some(0);

        {
            let send = pin!(controller.send_frame(frames.frame(0).unwrap()));
            let mut cx = core::task::Context::from_waker(core::task::Waker::noop());
            assert!(send.poll(&mut cx).is_pending());
        }

        assert!(controller.rounds.lock().has_room(true));
    }
}
