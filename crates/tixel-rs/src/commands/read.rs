use alloc::vec::Vec;

use tixel_protocol::SynchronizeResponse;
use tixel_rs_core::protocol::{ErrorKind, FirmwareVersion};

use crate::commands::{Decode, Distribution, Request, Synchronize, ToAll, ToOne};
use crate::datagram::Expansion;
use crate::device_info::{DeviceInfo, device_info};
use crate::error::{Error, convert_hal};
use crate::instruction::{self, FirmwareConfig, LaneHeartbeat, Response, RxFrame};

pub use crate::instruction::{EnableSync, ReadSyncStatus};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadConfig;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SetConfig(pub FirmwareConfig);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RestorePhaseCorrection;

macro_rules! renamed {
    ($name:ty => $inner:ty, $reply:ty, $output:ty, |$request:pat_param| $make:expr) => {
        impl Request for $name {
            type Output = $output;
            type Reply = $reply;

            fn expand(
                self,
                expansion: &mut Expansion<'_>,
            ) -> Result<impl Decode<Reply = Self::Reply> + use<>, Error> {
                let $request = self;
                $make.expand(expansion)
            }

            fn gather(replies: Vec<Self::Reply>) -> Result<Self::Output, Error> {
                <$inner as Request>::gather(replies)
            }
        }

        impl ToAll for $name {}
        impl ToOne for $name {}
    };
}

renamed!(
    ReadConfig => instruction::GatewayReadConfig,
    FirmwareConfig,
    Vec<FirmwareConfig>,
    |_| instruction::GatewayReadConfig
);
renamed!(
    SetConfig => instruction::GatewaySetConfig,
    (),
    (),
    |request| instruction::GatewaySetConfig(request.0)
);
renamed!(
    RestorePhaseCorrection => instruction::ArrayRestorePhaseCorrection,
    (),
    (),
    |_| instruction::ArrayRestorePhaseCorrection
);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StorePhaseCorrection;

renamed!(
    StorePhaseCorrection => instruction::ArrayStorePhaseCorrection,
    (),
    (),
    |_| instruction::ArrayStorePhaseCorrection
);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadFirmwareVersion;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadDeviceInfo;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Heartbeat;

impl Request for ReadFirmwareVersion {
    type Output = Vec<FirmwareVersion>;
    type Reply = FirmwareVersion;

    fn expand(
        self,
        expansion: &mut Expansion<'_>,
    ) -> Result<impl Decode<Reply = Self::Reply> + use<>, Error> {
        expansion.push_instruction(&instruction::ReadFirmwareVersion, Distribution::Broadcast)?;
        expansion.push_instruction(
            &instruction::ArrayReadFirmwareVersion,
            Distribution::Broadcast,
        )?;
        Ok(Pair(|device, gateway, arrays| {
            let version = decode(device, instruction::ReadFirmwareVersion, gateway)?;
            let arrays = decode(device, instruction::ArrayReadFirmwareVersion, arrays)?;
            firmware_version(device, version, &arrays)
        }))
    }

    fn gather(replies: Vec<FirmwareVersion>) -> Result<Vec<FirmwareVersion>, Error> {
        Ok(replies)
    }
}

impl Request for ReadDeviceInfo {
    type Output = Vec<DeviceInfo>;
    type Reply = DeviceInfo;

    fn expand(
        self,
        expansion: &mut Expansion<'_>,
    ) -> Result<impl Decode<Reply = Self::Reply> + use<>, Error> {
        expansion.push_instruction(&instruction::ReadDeviceInfo, Distribution::Broadcast)?;
        expansion.push_instruction(&instruction::ArrayReadDeviceInfo, Distribution::Broadcast)?;
        Ok(Pair(|device, gateway, arrays| {
            let gateway = decode(device, instruction::ReadDeviceInfo, gateway)?;
            let lanes = decode(device, instruction::ArrayReadDeviceInfo, arrays)?;
            device_info(device, gateway, &lanes)
        }))
    }

    fn gather(replies: Vec<DeviceInfo>) -> Result<Vec<DeviceInfo>, Error> {
        Ok(replies)
    }
}

impl Request for Heartbeat {
    type Output = Vec<Result<(), Error>>;
    type Reply = Result<(), Error>;

    fn expand(
        self,
        expansion: &mut Expansion<'_>,
    ) -> Result<impl Decode<Reply = Self::Reply> + use<>, Error> {
        expansion.push_instruction(&instruction::ArrayHeartbeat, Distribution::Broadcast)?;
        Ok(One(|device, frame| {
            let lanes = decode(device, instruction::ArrayHeartbeat, frame)?;
            Ok(device_health(device, &lanes))
        }))
    }

    fn gather(replies: Vec<Result<(), Error>>) -> Result<Vec<Result<(), Error>>, Error> {
        Ok(replies)
    }
}

impl ToAll for ReadFirmwareVersion {}
impl ToOne for ReadFirmwareVersion {}
impl ToAll for ReadDeviceInfo {}
impl ToOne for ReadDeviceInfo {}
impl ToAll for Heartbeat {}
impl ToOne for Heartbeat {}

impl Request for Synchronize {
    type Output = ();
    type Reply = SynchronizeResponse;

    fn expand(
        self,
        expansion: &mut Expansion<'_>,
    ) -> Result<impl Decode<Reply = Self::Reply> + use<>, Error> {
        expansion.push_instruction(&instruction::GatewaySynchronize, Distribution::Broadcast)?;
        Ok(One(|device, frame| {
            decode(device, instruction::GatewaySynchronize, frame)
        }))
    }

    fn gather(replies: Vec<SynchronizeResponse>) -> Result<(), Error> {
        let first = replies.first().map(|r| r.edge_sec.get());
        match replies
            .iter()
            .position(|r| r.late_periods != 0 || Some(r.edge_sec.get()) != first)
        {
            Some(device) => {
                tracing::debug!(
                    "device {device} started on PTP second {} ({} period(s) late), device 0 on {first:?}",
                    replies[device].edge_sec.get(),
                    replies[device].late_periods
                );
                Err(Error::Misaligned { device })
            }
            None => Ok(()),
        }
    }
}

impl ToAll for Synchronize {}

struct Pair<F>(F);

impl<R, F: FnMut(usize, RxFrame, RxFrame) -> Result<R, Error>> Decode for Pair<F> {
    type Reply = R;

    fn decode(&mut self, device: usize, frames: Vec<RxFrame>) -> Result<R, Error> {
        let [first, second] =
            <[RxFrame; 2]>::try_from(frames).map_err(|_| Error::InvalidResponse)?;
        (self.0)(device, first, second)
    }
}

struct One<F>(F);

impl<R, F: FnMut(usize, RxFrame) -> Result<R, Error>> Decode for One<F> {
    type Reply = R;

    fn decode(&mut self, device: usize, frames: Vec<RxFrame>) -> Result<R, Error> {
        let [frame] = <[RxFrame; 1]>::try_from(frames).map_err(|_| Error::InvalidResponse)?;
        (self.0)(device, frame)
    }
}

fn decode<I: instruction::Instruction>(
    device: usize,
    instruction: I,
    frame: RxFrame,
) -> Result<<I::Response as Response>::Output, Error> {
    instruction
        .create_response()
        .deserialize(frame)
        .map_err(|e| convert_hal(device, e))
}

fn firmware_version(
    device: usize,
    gateway: FirmwareVersion,
    arrays: &[FirmwareVersion],
) -> Result<FirmwareVersion, Error> {
    if arrays.iter().all(|&a| a == gateway) {
        Ok(gateway)
    } else {
        Err(Error::FirmwareVersionMismatch { device })
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_reports_one_version_only_when_all_its_firmware_agrees() {
        let v1 = FirmwareVersion::new(0, 1, 0);
        let v2 = FirmwareVersion::new(0, 1, 1);

        assert_eq!(firmware_version(0, v1, &[v1; 20]).unwrap(), v1);

        let mut stale = vec![v2; 20];
        stale[7] = v1;
        assert!(matches!(
            firmware_version(1, v2, &stale),
            Err(Error::FirmwareVersionMismatch { device: 1 })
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
}
