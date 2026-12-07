use zerocopy::{
    FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned,
    little_endian::{U16, U32},
};

use crate::FirmwareVersion;

#[repr(C)]
#[derive(Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout)]
pub struct ReadFirmwareVersionResponse {
    pub version: FirmwareVersion,
}

/// Header of a firmware staging write; the chunk follows the header. The same payload rides the
/// Tixel link and the UART leg, so the Gateway forwards it to the Arrays verbatim.
#[repr(C)]
#[derive(Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
pub struct WriteFirmwareBufRequest {
    pub offset: U32,
    pub len: U16,
}

impl WriteFirmwareBufRequest {
    pub fn new(offset: u32, len: u16) -> Self {
        Self {
            offset: offset.into(),
            len: len.into(),
        }
    }
}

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
