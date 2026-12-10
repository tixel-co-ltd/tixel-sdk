use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned, little_endian::U32};

use crate::FirmwareVersion;

#[repr(C)]
#[derive(Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout)]
pub struct ReadFirmwareVersionResponse {
    pub version: FirmwareVersion,
}

pub type WriteFirmwareBufRequest = super::WriteBufRequest;

#[repr(C)]
#[derive(Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
pub struct CheckFirmwareBufRequest {
    pub expected_crc: U32,
}

#[repr(C)]
#[derive(Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
pub struct FlashFirmwareRequest {
    pub offset: U32,
}
