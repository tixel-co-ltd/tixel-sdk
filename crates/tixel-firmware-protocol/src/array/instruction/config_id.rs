use zerocopy::{Immutable, IntoBytes, Unaligned};

use crate::array::{ArrayInstruction, ArrayTag};

#[derive(Debug, Clone, Copy, IntoBytes, Immutable, Unaligned)]
#[repr(C)]
pub struct ConfigId;

impl ArrayInstruction for ConfigId {
    const TAG: ArrayTag = ArrayTag::ConfigId;
    type Response = ();
}
