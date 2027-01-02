use zerocopy::{Immutable, IntoBytes, Unaligned};

use crate::array::{ArrayInstruction, ArrayTag, FaultSnapshot};

#[derive(Debug, Clone, Copy, IntoBytes, Immutable, Unaligned)]
#[repr(C)]
pub struct ReadLastFault;

impl ArrayInstruction for ReadLastFault {
    const TAG: ArrayTag = ArrayTag::ReadLastFault;
    type Response = FaultSnapshot;
}
