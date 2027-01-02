use zerocopy::{Immutable, IntoBytes, Unaligned};

use crate::array::{ArrayInstruction, ArrayTag};

#[derive(Debug, Clone, Copy, IntoBytes, Immutable, Unaligned)]
#[repr(C)]
pub struct Echo<const N: usize>(pub [u8; N]);

impl<const N: usize> ArrayInstruction for Echo<N> {
    const TAG: ArrayTag = ArrayTag::Echo;
    type Response = [u8; N];
}
