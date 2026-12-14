use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned, little_endian::U32};

use crate::FirmwareVersion;

#[repr(C)]
#[derive(Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout)]
pub struct ReadFirmwareVersionResponse {
    pub version: FirmwareVersion,
}

const _: () = assert!(size_of::<ReadFirmwareVersionResponse>() == 4);

pub type WriteFirmwareBufRequest = super::WriteBufRequest;

#[repr(C)]
#[derive(Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
pub struct CheckFirmwareBufRequest {
    pub expected_crc: U32,
}

const _: () = assert!(size_of::<CheckFirmwareBufRequest>() == 4);

#[repr(C)]
#[derive(Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
pub struct FlashFirmwareRequest {
    pub offset: U32,
}

const _: () = assert!(size_of::<FlashFirmwareRequest>() == 4);
