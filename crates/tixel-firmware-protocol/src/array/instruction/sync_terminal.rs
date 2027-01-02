use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned};

use crate::array::{ArrayInstruction, ArrayTag};

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[repr(C)]
pub struct SyncTerminal {
    pub terminal_id: u8,
}

impl ArrayInstruction for SyncTerminal {
    const TAG: ArrayTag = ArrayTag::SyncTerminal;
    type Response = ();
}
