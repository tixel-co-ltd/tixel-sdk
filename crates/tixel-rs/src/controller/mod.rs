pub(crate) mod open;
mod receiver;
mod send;
mod sync;

pub use open::{InitError, UnitEntry};
pub use receiver::{DeviceStats, Receiver};
pub use send::DeviceController;

use std::vec::Vec;

use tixel_rs_core::geometry::Geometry;
use tixel_rs_core::protocol::Tag;
use tokio::sync::{mpsc, oneshot};

use crate::commands::{Clear, Distribution, ReleaseFailsafe, Synchronize};
use crate::datagram::Frame;
use crate::error::Error;
use crate::instruction;
use crate::transport::Transport;

use receiver::Message;

pub struct Controller {
    geometry: Geometry,
    units: Vec<UnitEntry>,
    outbox: mpsc::Sender<Message>,
}

impl Controller {
    pub async fn open_with<T: Transport>(
        geometry: &Geometry,
        transport: T,
    ) -> Result<(Self, Receiver<T>), Error> {
        let (units, msg_id) = open::open(&transport, geometry.num_devices()).await?;
        let (outbox, inbox) = mpsc::channel(1);
        let receiver = Receiver::new(
            transport,
            units.iter().map(|unit| unit.addr).collect(),
            inbox,
            msg_id,
        );
        let controller = Self {
            geometry: geometry.clone(),
            units,
            outbox,
        };
        Ok((controller, receiver))
    }

    pub async fn init(&self) -> Result<(), Error> {
        self.wait_clocks_converged().await?;
        self.send(instruction::ArrayInit).await?;
        self.send(Clear).await?;
        self.send(ReleaseFailsafe).await?;
        loop {
            self.wait_clocks_converged().await?;
            match self.send(Synchronize).await {
                Err(e @ Error::Misaligned { .. }) => {
                    tracing::warn!("retrying synchronize: {e}")
                }
                result => return result,
            }
        }
    }

    #[must_use]
    pub fn geometry(&self) -> &Geometry {
        &self.geometry
    }

    pub async fn stats(&self) -> Result<Vec<DeviceStats>, Error> {
        let (reply, stats) = oneshot::channel();
        self.post(Message::Stats(reply)).await?;
        stats.await.map_err(|_| Error::ReceiverStopped)
    }

    #[must_use]
    pub fn num_devices(&self) -> usize {
        self.geometry.num_devices()
    }

    #[doc(hidden)]
    #[must_use]
    pub fn units(&self) -> &[UnitEntry] {
        &self.units
    }

    async fn post(&self, message: Message) -> Result<(), Error> {
        self.outbox
            .send(message)
            .await
            .map_err(|_| Error::ReceiverStopped)
    }
}

fn frame_tag(frame: Frame<'_>) -> Tag {
    match frame.distribution() {
        Distribution::Broadcast => frame.datagrams()[0].tag,
        Distribution::PerDevice => frame
            .datagrams()
            .iter()
            .map(|d| d.tag)
            .max_by_key(|tag| (tag.is_exclusive(), tag.is_array_forward()))
            .unwrap_or(Tag::Echo),
    }
}

#[cfg(test)]
mod tests {

    use crate::commands::{Clear, Synchronize};
    use crate::test_support::{
        ChainTransport, geometry, new_chain, open_chain, open_chain_configured, open_chain_with,
        settle,
    };
    use tixel_protocol::SynchronizeResponse;

    use std::future::Future;
    use std::pin::pin;
    use std::time::Duration;

    use bytes::Bytes;
    use tixel_rs_core::protocol::{ARRAY_PIPELINE_WINDOW, ErrorKind, MAX_PAYLOAD_SIZE};

    use crate::commands::{Request, ToAll};
    use crate::error::PayloadError;
    use crate::instruction::{ArrayClear, ArrayHeartbeat, ArrayInit, Echo};

    use super::*;

    const LONG: Duration = Duration::from_secs(3600);

    async fn still_pending(future: impl Future) -> bool {
        tokio::time::timeout(LONG, future).await.is_err()
    }

    #[tokio::test(start_paused = true)]
    async fn opening_with_init_synchronizes_after_releasing_the_failsafe() {
        let (_controller, chain) =
            open_chain_with(2, &crate::udp::TransportOption::default()).await;

        let sent: Vec<Tag> = chain.borrow().sent.iter().map(|&(tag, _)| tag).collect();
        let released = sent
            .iter()
            .position(|&t| t == Tag::ReleaseFailsafe)
            .unwrap();
        assert!(sent[released..].contains(&Tag::Synchronize));
    }

    #[tokio::test(start_paused = true)]
    async fn opening_with_init_retries_a_misaligned_synchronize() {
        let (_controller, chain) =
            open_chain_configured(2, &crate::udp::TransportOption::default(), |chain| {
                chain.misaligned_synchronizes = 2;
            })
            .await;

        let sent = &chain.borrow().sent;
        assert_eq!(
            sent.iter()
                .filter(|&&(tag, _)| tag == Tag::Synchronize)
                .count(),
            3
        );
    }

    #[tokio::test(start_paused = true)]
    async fn synchronize_succeeds_when_every_device_starts_on_the_same_edge() {
        let (controller, chain) = open_chain(3).await;
        chain.borrow_mut().synchronized = vec![SynchronizeResponse::new(42, 0); 3];

        controller.send(Synchronize).await.unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn synchronize_reports_a_device_that_started_late() {
        let (controller, chain) = open_chain(3).await;
        chain.borrow_mut().synchronized[1] = SynchronizeResponse::new(0, 1);

        assert!(matches!(
            controller.send(Synchronize).await,
            Err(Error::Misaligned { device: 1 })
        ));
    }

    #[tokio::test(start_paused = true)]
    async fn synchronize_reports_a_device_that_started_on_another_edge() {
        let (controller, chain) = open_chain(3).await;
        chain.borrow_mut().synchronized = vec![
            SynchronizeResponse::new(42, 0),
            SynchronizeResponse::new(42, 0),
            SynchronizeResponse::new(43, 0),
        ];

        assert!(matches!(
            controller.send(Synchronize).await,
            Err(Error::Misaligned { device: 2 })
        ));
    }

    #[tokio::test(start_paused = true)]
    async fn a_reply_that_arrives_while_nobody_awaits_is_kept() {
        let (controller, _) = open_chain(1).await;

        let held = controller.submit(Clear).await.unwrap();
        tokio::time::advance(LONG).await;
        controller.send(Synchronize).await.unwrap();

        held.await.unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn dropping_the_controller_stops_its_receiver() {
        let (controller, receiver) =
            Controller::open_with(&geometry(1), ChainTransport(new_chain(1)))
                .await
                .unwrap();
        let receiving = tokio::spawn(receiver.run(None));
        settle().await;

        drop(controller);

        receiving.await.unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn a_request_returns_one_output_per_unit_in_unit_order() {
        let (controller, _) = open_chain(3).await;

        let echoed = controller
            .send(Echo::new(Bytes::from_static(&[1, 2, 3])))
            .await
            .unwrap();

        assert_eq!(echoed, vec![Bytes::from_static(&[1, 2, 3]); 3]);
        assert_eq!(controller.units()[2].unit_id, 2);
    }

    #[tokio::test(start_paused = true)]
    async fn an_unanswered_reply_waits_until_its_future_is_dropped() {
        let (controller, chain) = open_chain(2).await;
        chain.borrow_mut().silent[1] = true;

        let pending = controller.submit(ArrayHeartbeat).await.unwrap();

        assert!(still_pending(pending).await);
    }

    #[tokio::test(start_paused = true)]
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

    #[tokio::test(start_paused = true)]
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

    #[tokio::test(start_paused = true)]
    #[should_panic(expected = "device index 1 is out of range for 1 devices")]
    async fn a_device_index_past_the_chain_panics() {
        let (controller, _) = open_chain(1).await;

        let _ = controller.device(1);
    }

    #[tokio::test(start_paused = true)]
    async fn a_full_window_waits_until_a_held_reply_is_dropped() {
        let (controller, chain) = open_chain(2).await;
        chain.borrow_mut().silent[1] = true;

        let mut held = Vec::new();
        for _ in 0..ARRAY_PIPELINE_WINDOW {
            held.push(controller.submit(ArrayHeartbeat).await.unwrap());
        }
        let mut next = pin!(controller.send(ArrayHeartbeat));
        assert!(still_pending(next.as_mut()).await);
        assert_eq!(chain.borrow().sent.len(), ARRAY_PIPELINE_WINDOW);

        chain.borrow_mut().silent[1] = false;
        held.pop();
        let _ = next.await;

        assert_eq!(chain.borrow().sent.len(), ARRAY_PIPELINE_WINDOW + 1);
        let stats = controller.stats().await.unwrap();
        assert_eq!(stats[0].sent, ARRAY_PIPELINE_WINDOW as u64 + 1);
        assert_eq!(stats[1].acked, 1);
    }

    #[tokio::test(start_paused = true)]
    async fn answered_rounds_leave_the_window_while_their_replies_are_held() {
        let (controller, chain) = open_chain(2).await;

        let mut held = Vec::new();
        for _ in 0..=ARRAY_PIPELINE_WINDOW {
            held.push(controller.submit(ArrayHeartbeat).await.unwrap());
        }
        controller.send(Echo::new(Bytes::new())).await.unwrap();

        assert_eq!(chain.borrow().sent.len(), ARRAY_PIPELINE_WINDOW + 2);
    }

    #[tokio::test(start_paused = true)]
    async fn gateway_commands_do_not_take_a_window_slot() {
        let (controller, chain) = open_chain(1).await;
        chain.borrow_mut().silent[0] = true;

        let mut held = Vec::new();
        for _ in 0..=ARRAY_PIPELINE_WINDOW {
            held.push(controller.submit(Echo::new(Bytes::new())).await.unwrap());
        }

        assert_eq!(controller.stats().await.unwrap()[0].sent, 0);
        assert_eq!(chain.borrow().sent.len(), ARRAY_PIPELINE_WINDOW + 1);
    }

    async fn assert_waits_for_the_window_to_drain<R: Request + ToAll>(request: R, tag: Tag) {
        let (controller, chain) = open_chain(1).await;
        chain.borrow_mut().unanswered_frames = 1;

        let held = controller.submit(ArrayHeartbeat).await.unwrap();
        let mut exclusive = pin!(controller.send(request));
        assert!(still_pending(exclusive.as_mut()).await);

        drop(held);
        exclusive.await.unwrap();
        assert_eq!(chain.borrow().sent[1].0, tag);
    }

    #[tokio::test(start_paused = true)]
    async fn an_exclusive_round_waits_for_the_window_to_drain() {
        assert_waits_for_the_window_to_drain(ArrayInit, Tag::ArrayInit).await;
    }

    #[tokio::test(start_paused = true)]
    async fn a_gateway_exclusive_round_waits_for_the_window_to_drain() {
        assert_waits_for_the_window_to_drain(ReleaseFailsafe, Tag::ReleaseFailsafe).await;
    }

    #[tokio::test(start_paused = true)]
    async fn a_per_device_frame_padded_with_nops_takes_a_window_slot() {
        let (controller, chain) = open_chain(2).await;
        chain.borrow_mut().unanswered_frames = 2 * ARRAY_PIPELINE_WINDOW;
        let bank = |dev: &crate::Device| {
            (dev.idx() == 1).then_some(crate::commands::ActivateModulationBank {
                bank: tixel_rs_core::value::ModulationBank::B0,
                transition_mode: tixel_rs_core::value::TransitionMode::Immediate,
            })
        };

        let mut held = Vec::new();
        for _ in 0..ARRAY_PIPELINE_WINDOW {
            held.push(
                controller
                    .submit(crate::commands::each(bank))
                    .await
                    .unwrap(),
            );
        }
        let mut next = pin!(controller.send(crate::commands::each(bank)));
        assert!(still_pending(next.as_mut()).await);

        let sent = chain.borrow().sent.clone();
        assert_eq!(sent[0].0, Tag::Echo);
        assert_eq!(sent.len(), 2 * ARRAY_PIPELINE_WINDOW);
    }

    #[tokio::test(start_paused = true)]
    async fn replies_are_counted_per_unit() {
        let (controller, chain) = open_chain(2).await;
        chain.borrow_mut().errors[1] = ErrorKind::UartTimeout;

        let first = controller.submit(ArrayHeartbeat).await.unwrap();
        let second = controller.submit(ArrayHeartbeat).await.unwrap();
        let _ = (first.await, second.await);

        let stats = controller.stats().await.unwrap();
        assert_eq!((stats[0].sent, stats[0].acked), (2, 2));
        assert_eq!(stats[0].device_errors, 0);
        assert_eq!((stats[1].acked, stats[1].device_errors), (0, 2));
    }

    #[tokio::test(start_paused = true)]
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

    #[tokio::test(start_paused = true)]
    async fn a_reply_dropped_right_after_submit_still_goes_out() {
        let (controller, chain) = open_chain(2).await;

        drop(controller.submit(ArrayClear).await.unwrap());
        controller.send(Echo::new(Bytes::new())).await.unwrap();

        assert_eq!(chain.borrow().sent[0].0, Tag::ArrayClear);
    }
}
