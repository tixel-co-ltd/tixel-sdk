use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned};

use crate::FirmwareVersion;

pub const GATEWAY_UID_LEN: usize = 12;

pub const ARRAY_UID_LEN: usize = 8;

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, FromBytes, IntoBytes, Immutable, KnownLayout)]
#[cfg_attr(feature = "impl-debug", derive(Debug))]
pub struct DeviceInfoResponse {
    pub bootloader_version: FirmwareVersion,
    pub uid: [u8; GATEWAY_UID_LEN],
}

const _: () = assert!(size_of::<DeviceInfoResponse>() == 16);

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[cfg_attr(any(feature = "impl-debug", test), derive(Debug))]
pub struct ArrayDeviceInfo {
    bootloader_version: [u8; size_of::<FirmwareVersion>()],
    pub uid: [u8; ARRAY_UID_LEN],
}

const _: () = assert!(size_of::<ArrayDeviceInfo>() == 12);

impl ArrayDeviceInfo {
    pub fn new(bootloader_version: FirmwareVersion, uid: [u8; ARRAY_UID_LEN]) -> Self {
        let mut bytes = [0; size_of::<FirmwareVersion>()];
        bytes.copy_from_slice(bootloader_version.as_bytes());
        Self {
            bootloader_version: bytes,
            uid,
        }
    }

    pub fn bootloader_version(&self) -> FirmwareVersion {
        FirmwareVersion::read_from_bytes(&self.bootloader_version)
            .unwrap_or(FirmwareVersion::UNKNOWN)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_array_entry_is_the_version_followed_by_the_uid() {
        let info = ArrayDeviceInfo::new(FirmwareVersion::new(1, 2, 0x0304), [9; ARRAY_UID_LEN]);
        assert_eq!(info.as_bytes(), [1, 2, 4, 3, 9, 9, 9, 9, 9, 9, 9, 9]);
        assert!(info.bootloader_version() == FirmwareVersion::new(1, 2, 0x0304));
    }

    #[test]
    fn the_gateway_response_is_the_version_followed_by_the_uid() {
        let response = DeviceInfoResponse {
            bootloader_version: FirmwareVersion::UNKNOWN,
            uid: [7; GATEWAY_UID_LEN],
        };
        assert_eq!(response.as_bytes()[..4], [0xFF; 4]);
        assert_eq!(response.as_bytes()[4..], [7; GATEWAY_UID_LEN]);
    }
}
