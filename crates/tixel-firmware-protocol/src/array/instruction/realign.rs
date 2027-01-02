use zerocopy::{Immutable, IntoBytes, Unaligned};

use crate::array::{ArrayInstruction, ArrayTag};

#[derive(Debug, Clone, Copy, IntoBytes, Immutable, Unaligned)]
#[repr(C)]
pub struct Realign;

impl ArrayInstruction for Realign {
    const TAG: ArrayTag = ArrayTag::Realign;
    type Response = ();
}
