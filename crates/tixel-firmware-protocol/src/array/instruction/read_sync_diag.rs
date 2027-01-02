use zerocopy::{Immutable, IntoBytes, Unaligned};

use crate::array::{ArrayInstruction, ArrayTag, SyncDiag};

#[derive(Debug, Clone, Copy, IntoBytes, Immutable, Unaligned)]
#[repr(C)]
pub struct ReadSyncDiag;

impl ArrayInstruction for ReadSyncDiag {
    const TAG: ArrayTag = ArrayTag::ReadSyncDiag;
    type Response = SyncDiag;
}
