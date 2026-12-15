mod inflight;
pub(crate) mod open;
mod round;
mod send;
mod sync;

pub use inflight::DeviceStats;
pub use open::{InitError, UnitEntry};
pub use send::DeviceController;

use alloc::vec::Vec;
use core::sync::atomic::AtomicU16;

use tixel_rs_core::geometry::Geometry;
use tixel_rs_core::protocol::Tag;

use crate::commands::{Clear, Distribution, ReleaseFailsafe, Synchronize};
use crate::datagram::Frame;
use crate::error::Error;
use crate::instruction;
use crate::lock::Lock;
use crate::transport::Transport;
#[cfg(feature = "std")]
use crate::udp::TokioUdpTransport;
use crate::udp::TransportOption;

use inflight::Rounds;

#[cfg(feature = "std")]
pub struct Controller<T: Transport = TokioUdpTransport> {
    geometry: Geometry,
    transport: T,
    units: Vec<UnitEntry>,
    msg_id: AtomicU16,
    rounds: Lock<Rounds<T>>,
}

#[cfg(not(feature = "std"))]
pub struct Controller<T: Transport> {
    geometry: Geometry,
    transport: T,
    units: Vec<UnitEntry>,
    msg_id: AtomicU16,
    rounds: Lock<Rounds<T>>,
}

#[cfg(feature = "std")]
impl Controller<TokioUdpTransport> {
    pub async fn open(geometry: &Geometry, option: &TransportOption) -> Result<Self, Error> {
        let transport = crate::udp::resolve(option).await?;
        Self::open_with(geometry, transport, option).await
    }
}

impl<T: Transport> Controller<T> {
    pub async fn open_with(
        geometry: &Geometry,
        transport: T,
        option: &TransportOption,
    ) -> Result<Self, Error> {
        let (units, msg_id) = open::open(&transport, geometry.num_devices()).await?;
        let controller = Self {
            geometry: geometry.clone(),
            rounds: Lock::new(Rounds::new(units.len())),
            transport,
            units,
            msg_id: AtomicU16::new(msg_id),
        };
        if option.init_on_open {
            controller.wait_clocks_converged().await?;
            controller.request(instruction::ArrayInit).await?;
            controller.send(Clear).await?;
            controller.send(ReleaseFailsafe).await?;
            loop {
                controller.wait_clocks_converged().await?;
                match controller.send(Synchronize).await {
                    Err(e @ Error::Misaligned { .. }) => {
                        tracing::warn!("retrying synchronize: {e}")
                    }
                    result => break result?,
                }
            }
        }
        Ok(controller)
    }

    #[must_use]
    pub fn geometry(&self) -> &Geometry {
        &self.geometry
    }

    #[must_use]
    pub fn stats(&self) -> Vec<DeviceStats> {
        if let Err(e) = self.drain() {
            tracing::warn!("failed to drain replies before reading stats: {e}");
        }
        self.rounds.lock().stats()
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

    pub async fn reboot(self) -> Result<(), Error> {
        for unit in (0..self.units.len()).rev() {
            self.request_to(unit, instruction::GatewayReboot).await?;
        }
        Ok(())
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
    use crate::test_support::{open_chain, open_chain_configured, open_chain_with};
    use tixel_protocol::SynchronizeResponse;

    use super::inflight::ROUND_TTL;
    use super::*;

    #[tokio::test]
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

    #[tokio::test]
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

    #[tokio::test]
    async fn synchronize_succeeds_when_every_device_starts_on_the_same_edge() {
        let (controller, chain) = open_chain(3).await;
        chain.borrow_mut().synchronized = vec![SynchronizeResponse::new(42, 0); 3];

        controller.send(Synchronize).await.unwrap();
    }

    #[tokio::test]
    async fn synchronize_reports_a_device_that_started_late() {
        let (controller, chain) = open_chain(3).await;
        chain.borrow_mut().synchronized[1] = SynchronizeResponse::new(0, 1);

        assert!(matches!(
            controller.send(Synchronize).await,
            Err(Error::Misaligned { device: 1 })
        ));
    }

    #[tokio::test]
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

    #[tokio::test]
    async fn a_reply_held_across_a_long_wait_outlives_the_round_ttl() {
        let (controller, chain) = open_chain(1).await;

        let held = controller.submit(Clear).await.unwrap();
        chain.borrow_mut().now_ns += 2 * ROUND_TTL.as_nanos() as u64;
        controller.send(Synchronize).await.unwrap();

        assert!(chain.borrow().now_ns > ROUND_TTL.as_nanos() as u64);
        held.await.unwrap();
    }
}
