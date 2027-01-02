use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned, little_endian::U16};

use crate::array::{ArrayInstruction, ArrayTag, NUM_BLOCKS_PER_LANE};

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[repr(transparent)]
pub struct WriteOutputMask(pub [U16; NUM_BLOCKS_PER_LANE]);

impl ArrayInstruction for WriteOutputMask {
    const TAG: ArrayTag = ArrayTag::WriteOutputMask;
    type Response = ();
}
