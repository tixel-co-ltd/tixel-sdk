use alloc::vec::Vec;
use core::fmt;

use tixel_protocol::{DeviceInfoResponse, GATEWAY_UID_LEN};
use tixel_rs_core::FirmwareVersion;
use tixel_rs_core::protocol::ErrorKind;

use crate::error::Error;
use crate::instruction::LaneDeviceInfo;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SerialNumber(pub [u8; GATEWAY_UID_LEN]);

impl fmt::Display for SerialNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|b| write!(f, "{b:02x}"))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeviceInfo {
    pub serial_number: SerialNumber,
    pub bootloader_version: Option<FirmwareVersion>,
}

pub(crate) fn merge_device_info(
    gateway: Vec<DeviceInfoResponse>,
    arrays: &[Vec<LaneDeviceInfo>],
) -> Result<Vec<DeviceInfo>, Error> {
    gateway
        .into_iter()
        .zip(arrays)
        .enumerate()
        .map(|(device, (gateway, lanes))| {
            if let Some(kind) = lanes
                .iter()
                .map(|lane| lane.status())
                .find(|status| status.is_uart_error())
            {
                return Err(Error::device(device, kind));
            }
            let blocks =
                lanes
                    .iter()
                    .flat_map(|lane| &lane.blocks)
                    .map(|block| match block.status() {
                        Some(ErrorKind::NoError) => block.body.bootloader_version(),
                        _ => FirmwareVersion::UNKNOWN,
                    });
            let bootloader_version = core::iter::once(gateway.bootloader_version)
                .chain(blocks)
                .map(|v| (v != FirmwareVersion::UNKNOWN).then_some(v))
                .collect::<Option<Vec<_>>>()
                .and_then(|versions| versions.into_iter().min());
            Ok(DeviceInfo {
                serial_number: SerialNumber(gateway.uid),
                bootloader_version,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use alloc::vec;
    use tixel_protocol::{LANES_PER_UNIT, NUM_BLOCKS_PER_LANE};
    use zerocopy::FromZeros;

    use super::*;

    fn lanes(version: impl Fn(usize) -> (ErrorKind, FirmwareVersion)) -> Vec<LaneDeviceInfo> {
        (0..LANES_PER_UNIT)
            .map(|lane| {
                let mut slot = LaneDeviceInfo::new_zeroed();
                slot.set_status(ErrorKind::NoError);
                for (dev, block) in slot.blocks.iter_mut().enumerate() {
                    let (status, v) = version(lane * NUM_BLOCKS_PER_LANE + dev);
                    block.set_status(status);
                    block.body = tixel_protocol::ArrayDeviceInfo::new(v, [dev as u8; 8]);
                }
                slot
            })
            .collect()
    }

    fn gateway(v: FirmwareVersion) -> DeviceInfoResponse {
        DeviceInfoResponse {
            bootloader_version: v,
            uid: [0xAB; 12],
        }
    }

    #[test]
    fn a_device_reports_its_oldest_bootloader_and_the_gateway_uid_as_serial() {
        let old = FirmwareVersion::new(0, 1, 0);
        let new = FirmwareVersion::new(0, 2, 0);
        let merged = merge_device_info(
            vec![gateway(new)],
            &[lanes(|i| {
                (ErrorKind::NoError, if i == 13 { old } else { new })
            })],
        )
        .unwrap();
        assert_eq!(merged[0].bootloader_version, Some(old));
        assert_eq!(merged[0].serial_number, SerialNumber([0xAB; 12]));
        assert_eq!(
            merged[0].serial_number.to_string(),
            "abababababababababababab"
        );
    }

    #[test]
    fn a_device_with_any_unversioned_bootloader_reports_none() {
        let v = FirmwareVersion::new(0, 1, 0);
        for (gw, array) in [
            (FirmwareVersion::UNKNOWN, (ErrorKind::NoError, v)),
            (v, (ErrorKind::NoError, FirmwareVersion::UNKNOWN)),
            (v, (ErrorKind::UnknownCommand, v)),
        ] {
            let merged = merge_device_info(vec![gateway(gw)], &[lanes(|_| array)]).unwrap();
            assert_eq!(merged[0].bootloader_version, None);
        }
    }

    #[test]
    fn a_lane_transport_error_fails_the_device() {
        let v = FirmwareVersion::new(0, 1, 0);
        let mut array = lanes(|_| (ErrorKind::NoError, v));
        array[2].set_status(ErrorKind::UartTimeout);
        assert!(matches!(
            merge_device_info(
                vec![gateway(v), gateway(v)],
                &[lanes(|_| (ErrorKind::NoError, v)), array]
            ),
            Err(Error::DeviceError { device: 1, .. })
        ));
    }
}
