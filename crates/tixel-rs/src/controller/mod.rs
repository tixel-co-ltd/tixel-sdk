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

use crate::commands::{Clear, Distribution, ReleaseFailsafe};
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
            controller.send(Clear).await?.await?;
            controller.send(ReleaseFailsafe).await?.await?;
            controller.synchronize().await?;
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

    pub async fn store_phase_correction(&self) -> Result<(), Error> {
        let stored = self
            .request(instruction::ArrayStorePhaseCorrection)
            .await
            .map(|_| ());
        stored.and(self.synchronize().await)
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
    use tixel_rs_core::protocol::ErrorKind;

    use crate::commands::{Clear, Synchronize};
    use crate::test_support::{open_chain, open_chain_with};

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
        assert!(sent[released..].contains(&Tag::ArrayRealign));
    }

    #[tokio::test]
    async fn storing_the_phase_correction_resynchronizes_even_when_the_store_fails() {
        let (controller, chain) = open_chain(2).await;
        chain.borrow_mut().failing_tag = Some((
            Tag::ArrayStorePhaseCorrection,
            ErrorKind::PhaseCorrectionStoreFailed,
        ));

        let result = controller.store_phase_correction().await;

        assert!(matches!(
            result,
            Err(Error::DeviceError {
                kind: crate::ErrorKind::PhaseCorrectionStoreFailed,
                ..
            })
        ));
        let sent: Vec<Tag> = chain.borrow().sent.iter().map(|&(tag, _)| tag).collect();
        let stored = sent
            .iter()
            .position(|&t| t == Tag::ArrayStorePhaseCorrection)
            .unwrap();
        assert!(sent[stored..].contains(&Tag::ArrayRealign));
        assert!(!sent.contains(&Tag::ArrayInit));
    }

    #[tokio::test]
    async fn a_reply_held_across_a_synchronize_outlives_the_round_ttl() {
        let (controller, chain) = open_chain(1).await;
        chain.borrow_mut().free_run_polls = 60;

        let held = controller.send(Clear).await.unwrap();
        controller.send(Synchronize).await.unwrap().await.unwrap();

        assert!(chain.borrow().now_ns > ROUND_TTL.as_nanos() as u64);
        held.await.unwrap();
    }
}
