mod inflight;
pub(crate) mod open;
mod response;
mod round;
mod sync;

pub use inflight::{DeviceStats, InflightFrames};
pub use open::{InitError, UnitEntry};
pub use response::Response;

use alloc::vec::Vec;
use core::future::Future;
use core::sync::atomic::AtomicU16;
use core::time::Duration;

use tixel_rs_core::geometry::Geometry;
use tixel_rs_core::protocol::{ARRAY_PIPELINE_WINDOW, ErrorKind, FirmwareVersion, Tag};

use crate::commands::{Clear, Command, ConfigureFociGeometry, Distribution, ReleaseFailsafe};
use crate::datagram::{Frame, Frames};
use crate::device_info::{DeviceInfo, merge_device_info};
use crate::error::{Error, convert_hal};
use crate::instruction::{self, FirmwareConfig, LaneHeartbeat, check_response_error};
use crate::lock::Lock;
use crate::transport::Transport;
#[cfg(feature = "std")]
use crate::udp::TokioUdpTransport;
use crate::udp::TransportOption;

use inflight::Rounds;
use round::Payloads;

const NO_DEADLINE: Duration = Duration::ZERO;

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
            controller
                .request(instruction::ArrayInit, NO_DEADLINE)
                .await?;
            controller.send(Clear).await?;
            controller.send(ReleaseFailsafe).await?;
            controller.synchronize().await?;
        }
        Ok(controller)
    }

    #[must_use]
    pub fn geometry(&self) -> &Geometry {
        &self.geometry
    }

    pub async fn configure_foci_geometry(&self) -> Result<(), Error> {
        self.send(ConfigureFociGeometry).await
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

    pub fn send<C: Command>(
        &self,
        cmd: C,
    ) -> impl Future<Output = Result<(), Error>> + use<'_, C, T> {
        let frames = Frames::encode(&self.geometry, cmd);
        async move { self.send_frames(&frames?).await }
    }

    pub async fn send_frames(&self, frames: &Frames) -> Result<(), Error> {
        for frame in frames {
            let msg_id = self.send_frame(frame).await?;
            self.collect(msg_id).await?.check()?;
        }
        Ok(())
    }

    pub async fn send_frames_streaming(&self, frames: &Frames) -> Result<(), Error> {
        let mut inflight = InflightFrames::default();
        let sent = async {
            for frame in frames {
                let keep = if frame_tag(frame) == Tag::ArrayRealign {
                    0
                } else {
                    ARRAY_PIPELINE_WINDOW - 1
                };
                while inflight.len() > keep {
                    inflight
                        .collect_oldest(self)
                        .await?
                        .expect("inflight is not empty")
                        .check()?;
                }
                inflight.push(self.send_frame(frame).await?);
            }
            Ok(())
        }
        .await;
        let mut first_error = sent.err();
        while let Some(oldest) = inflight.collect_oldest(self).await.transpose() {
            if let Err(e) = oldest.and_then(|r| r.check()) {
                first_error.get_or_insert(e);
            }
        }
        first_error.map_or(Ok(()), Err)
    }

    pub async fn send_frame(&self, frame: Frame<'_>) -> Result<u16, Error> {
        let tag = frame_tag(frame);
        let payloads = match frame.distribution() {
            Distribution::Broadcast => Payloads::Broadcast(frame.datagrams()[0].payload()),
            Distribution::PerDevice => Payloads::PerUnit(frame.datagrams()),
        };
        if tag == Tag::ArrayRealign {
            self.synchronize().await?;
            return self
                .start_round(Tag::Echo, Payloads::Broadcast(&[]), true, NO_DEADLINE)
                .await;
        }
        self.start_round(tag, payloads, true, NO_DEADLINE).await
    }

    pub async fn collect(&self, msg_id: u16) -> Result<Response, Error> {
        let replies = self.collect_round(msg_id, NO_DEADLINE).await?;
        Ok(Response {
            results: replies
                .iter()
                .map(|(unit, frame)| check_response_error(frame).map_err(|e| convert_hal(*unit, e)))
                .collect(),
        })
    }

    pub async fn read_firmware_version(&self) -> Result<Vec<FirmwareVersion>, Error> {
        let gateway = self
            .request(instruction::ReadFirmwareVersion, NO_DEADLINE)
            .await?;
        let arrays = self
            .request(instruction::ArrayReadFirmwareVersion, NO_DEADLINE)
            .await?;
        merge_firmware_versions(gateway, &arrays)
    }

    pub async fn read_device_info(&self) -> Result<Vec<DeviceInfo>, Error> {
        let mut gateway = Vec::with_capacity(self.units.len());
        for unit in 0..self.units.len() {
            gateway.push(
                self.request_to(unit, instruction::ReadDeviceInfo, NO_DEADLINE)
                    .await?,
            );
        }
        let arrays = self
            .request(instruction::ArrayReadDeviceInfo, NO_DEADLINE)
            .await?;
        merge_device_info(gateway, &arrays)
    }

    pub async fn heartbeat(&self) -> Result<Vec<Result<(), Error>>, Error> {
        Ok(self
            .request(instruction::ArrayHeartbeat, NO_DEADLINE)
            .await?
            .iter()
            .enumerate()
            .map(|(device, lanes)| device_health(device, lanes))
            .collect())
    }

    pub async fn store_phase_correction(&self) -> Result<(), Error> {
        let stored = self
            .request(instruction::ArrayStorePhaseCorrection, NO_DEADLINE)
            .await
            .map(|_| ());
        stored.and(self.synchronize().await)
    }

    pub async fn restore_phase_correction(&self) -> Result<(), Error> {
        self.request(instruction::ArrayRestorePhaseCorrection, NO_DEADLINE)
            .await
            .map(|_| ())
    }

    pub async fn reboot(self) -> Result<(), Error> {
        for unit in (0..self.units.len()).rev() {
            self.request_to(unit, instruction::GatewayReboot, NO_DEADLINE)
                .await?;
        }
        Ok(())
    }

    pub async fn set_config(&self, config: FirmwareConfig) -> Result<(), Error> {
        self.request(instruction::GatewaySetConfig(config), NO_DEADLINE)
            .await
            .map(|_| ())
    }

    pub async fn read_config(&self) -> Result<Vec<FirmwareConfig>, Error> {
        self.request(instruction::GatewayReadConfig, NO_DEADLINE)
            .await
    }
}

fn merge_firmware_versions(
    gateway: Vec<FirmwareVersion>,
    arrays: &[Vec<FirmwareVersion>],
) -> Result<Vec<FirmwareVersion>, Error> {
    gateway
        .into_iter()
        .zip(arrays)
        .enumerate()
        .map(|(device, (version, arrays))| {
            if arrays.iter().all(|&a| a == version) {
                Ok(version)
            } else {
                Err(Error::FirmwareVersionMismatch { device })
            }
        })
        .collect()
}

fn device_health(device: usize, lanes: &[LaneHeartbeat]) -> Result<(), Error> {
    let kind = lanes
        .iter()
        .map(|lane| lane.status)
        .find(|status| status.is_uart_error())
        .or_else(|| {
            lanes
                .iter()
                .flat_map(|lane| lane.blocks)
                .find(|&k| k != ErrorKind::NoError)
        });
    kind.map_or(Ok(()), |kind| Err(Error::device(device, kind)))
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
    use crate::test_support::{open_chain, open_chain_with};

    use super::inflight::ROUND_TTL;
    use super::*;

    #[test]
    fn a_device_reports_one_version_only_when_all_its_firmware_agrees() {
        let v1 = FirmwareVersion::new(0, 1, 0);
        let v2 = FirmwareVersion::new(0, 1, 1);

        let merged = merge_firmware_versions(vec![v1, v2], &[vec![v1; 20], vec![v2; 20]]).unwrap();
        assert_eq!(merged, vec![v1, v2]);

        let mut stale = vec![v2; 20];
        stale[7] = v1;
        assert!(matches!(
            merge_firmware_versions(vec![v1, v2], &[vec![v1; 20], stale]),
            Err(Error::FirmwareVersionMismatch { device: 1 })
        ));
        assert!(matches!(
            merge_firmware_versions(vec![v1], &[vec![v2; 20]]),
            Err(Error::FirmwareVersionMismatch { device: 0 })
        ));
    }

    #[test]
    fn block_health_reports_lane_errors_before_block_errors() {
        let healthy = LaneHeartbeat {
            status: ErrorKind::NoError,
            blocks: [ErrorKind::NoError; 5],
        };
        assert!(device_health(0, &vec![healthy.clone(); 4]).is_ok());

        let mut block_fault = healthy.clone();
        block_fault.status = ErrorKind::NotInitialized;
        block_fault.blocks[3] = ErrorKind::NotInitialized;
        let lane_fault = LaneHeartbeat {
            status: ErrorKind::UartTimeout,
            blocks: [ErrorKind::NoError; 5],
        };
        assert!(matches!(
            device_health(
                2,
                &[
                    healthy.clone(),
                    block_fault.clone(),
                    healthy.clone(),
                    healthy.clone()
                ]
            ),
            Err(Error::DeviceError {
                device: 2,
                kind: crate::ErrorKind::NotInitialized,
                ..
            })
        ));
        assert!(matches!(
            device_health(
                1,
                &[healthy.clone(), block_fault, lane_fault, healthy.clone()]
            ),
            Err(Error::DeviceError {
                device: 1,
                kind: crate::ErrorKind::InternalFault,
                ..
            })
        ));
    }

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
    async fn streaming_collects_the_frames_in_flight_before_a_synchronize() {
        let (controller, chain) = open_chain(1).await;
        chain.borrow_mut().free_run_polls = 60;
        let frames = crate::Frames::encode(
            controller.geometry(),
            (crate::commands::Clear, crate::commands::Synchronize),
        )
        .unwrap();

        controller.send_frames_streaming(&frames).await.unwrap();

        assert!(chain.borrow().now_ns > ROUND_TTL.as_nanos() as u64);
    }
}
