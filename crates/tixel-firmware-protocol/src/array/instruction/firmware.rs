use zerocopy::{
    FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned,
    little_endian::{U16, U32},
};

use crate::array::{ArrayInstruction, ArrayTag};

const FLASH_TIMEOUT_MS: u16 = 3000;

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[repr(C)]
pub struct WriteFirmwareBuf {
    pub offset: U32,
    pub len: U16,
    data: [u8; Self::MAX_CHUNK_SIZE],
}

impl WriteFirmwareBuf {
    pub const MAX_CHUNK_SIZE: usize = 138;

    pub fn new(offset: u32, chunk: &[u8]) -> Self {
        let mut data = [0; Self::MAX_CHUNK_SIZE];
        data[..chunk.len()].copy_from_slice(chunk);
        Self {
            offset: offset.into(),
            len: (chunk.len() as u16).into(),
            data,
        }
    }

    pub fn data(&self) -> Option<&[u8]> {
        self.data.get(..self.len.get() as usize)
    }
}

impl ArrayInstruction for WriteFirmwareBuf {
    const TAG: ArrayTag = ArrayTag::WriteFirmwareBuf;
    type Response = ();
}

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[repr(C)]
pub struct CheckFirmwareBuf {
    pub expected_crc: U32,
}

impl CheckFirmwareBuf {
    pub fn new(expected_crc: u32) -> Self {
        Self {
            expected_crc: expected_crc.into(),
        }
    }
}

impl ArrayInstruction for CheckFirmwareBuf {
    const TAG: ArrayTag = ArrayTag::CheckFirmwareBuf;
    type Response = ();
}

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[repr(C)]
pub struct FlashFirmware {
    pub offset: U32,
}

impl FlashFirmware {
    pub fn new(offset: u32) -> Self {
        Self {
            offset: offset.into(),
        }
    }
}

impl ArrayInstruction for FlashFirmware {
    const TAG: ArrayTag = ArrayTag::FlashFirmware;
    const TIMEOUT_MS: u16 = FLASH_TIMEOUT_MS;
    type Response = ();
}

#[derive(Debug, Clone, Copy, IntoBytes, Immutable, Unaligned)]
#[repr(C)]
pub struct UpdateFirmware;

impl ArrayInstruction for UpdateFirmware {
    const TAG: ArrayTag = ArrayTag::UpdateFirmware;
    const TIMEOUT_MS: u16 = FLASH_TIMEOUT_MS;
    type Response = ();
}

#[derive(Debug, Clone, Copy, IntoBytes, Immutable, Unaligned)]
#[repr(C)]
pub struct CommitFirmwareUpdate;

impl ArrayInstruction for CommitFirmwareUpdate {
    const TAG: ArrayTag = ArrayTag::CommitFirmwareUpdate;
    const TIMEOUT_MS: u16 = FLASH_TIMEOUT_MS;
    type Response = ();
}
