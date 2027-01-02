use zerocopy::{Immutable, IntoBytes, Unaligned};

use crate::array::{ArrayInstruction, ArrayTag};

#[derive(Debug, Clone, Copy, IntoBytes, Immutable, Unaligned)]
#[repr(C)]
pub struct Heartbeat;

impl ArrayInstruction for Heartbeat {
    const TAG: ArrayTag = ArrayTag::Heartbeat;
    type Response = ();
}
