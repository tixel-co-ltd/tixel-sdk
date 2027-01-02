use zerocopy::{
    FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned,
    little_endian::{U16, U32},
};

use super::GatewayInstruction;
use crate::gateway::Tag;

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[repr(C)]
pub struct GatewayWriteFirmwareBuf {
    pub offset: U32,
    pub len: U16,
    data: [u8; Self::MAX_CHUNK_SIZE],
}

impl GatewayWriteFirmwareBuf {
    pub fn data(&self) -> Option<&[u8]> {
        self.data.get(..self.len.get() as usize)
    }
}

impl GatewayWriteFirmwareBuf {
    pub const MAX_CHUNK_SIZE: usize = 1024;

    pub fn new(offset: u32, chunk: &[u8]) -> Self {
        let mut data = [0; Self::MAX_CHUNK_SIZE];
        data[..chunk.len()].copy_from_slice(chunk);
        Self {
            offset: offset.into(),
            len: (chunk.len() as u16).into(),
            data,
        }
    }
}

impl GatewayInstruction for GatewayWriteFirmwareBuf {
    type Response = ();

    fn tag() -> Tag {
        Tag::GatewayWriteFirmwareBuf
    }
}

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[repr(C)]
pub struct GatewayCheckFirmwareBuf {
    pub expected_crc: U32,
}

impl GatewayCheckFirmwareBuf {
    pub fn new(expected_crc: u32) -> Self {
        Self {
            expected_crc: expected_crc.into(),
        }
    }
}

impl GatewayInstruction for GatewayCheckFirmwareBuf {
    type Response = ();

    fn tag() -> Tag {
        Tag::GatewayCheckFirmwareBuf
    }
}

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[repr(C)]
pub struct GatewayFlashFirmware {
    pub offset: U32,
}

impl GatewayFlashFirmware {
    pub fn new(offset: u32) -> Self {
        Self {
            offset: offset.into(),
        }
    }
}

impl GatewayInstruction for GatewayFlashFirmware {
    type Response = ();

    fn tag() -> Tag {
        Tag::GatewayFlashFirmware
    }
}

#[derive(Debug, Clone, Copy, IntoBytes, Immutable)]
#[repr(C)]
pub struct GatewayUpdateFirmware;

impl GatewayInstruction for GatewayUpdateFirmware {
    type Response = ();

    fn tag() -> Tag {
        Tag::GatewayUpdateFirmware
    }
}

#[derive(Debug, Clone, Copy, IntoBytes, Immutable)]
#[repr(C)]
pub struct GatewayCommitFirmwareUpdate;

impl GatewayInstruction for GatewayCommitFirmwareUpdate {
    type Response = ();

    fn tag() -> Tag {
        Tag::GatewayCommitFirmwareUpdate
    }
}

#[derive(Debug, Clone, Copy, IntoBytes, Immutable)]
#[repr(C)]
pub struct GatewayReboot;

impl GatewayInstruction for GatewayReboot {
    type Response = ();

    fn tag() -> Tag {
        Tag::GatewayReboot
    }
}
