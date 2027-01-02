use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned, little_endian::U16};

use crate::array::{ArrayInstruction, ArrayTag};

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[repr(C)]
pub struct WritePulseWidthBuf {
    pub offset: U16,
    pub widths: [u8; Self::CHUNK_SIZE],
}

impl WritePulseWidthBuf {
    pub const CHUNK_SIZE: usize = 128;
}

impl ArrayInstruction for WritePulseWidthBuf {
    const TAG: ArrayTag = ArrayTag::WritePulseWidthBuf;
    type Response = ();
}
