use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout};

use crate::{FirmwareVersion, array::Uid};

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, FromBytes, IntoBytes, Immutable, KnownLayout)]
#[cfg_attr(any(feature = "impl-debug", test), derive(Debug))]
pub struct DeviceInfo {
    pub bootloader_version: FirmwareVersion,
    pub firmware_version: FirmwareVersion,
    pub uid: Uid,
}

const _: () = assert!(size_of::<DeviceInfo>() == 16);
