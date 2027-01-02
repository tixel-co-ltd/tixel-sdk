use zerocopy::{Immutable, IntoBytes, Unaligned};

use crate::array::{ArrayInstruction, ArrayTag, DeviceInfo};

#[derive(Debug, Clone, Copy, IntoBytes, Immutable, Unaligned)]
#[repr(C)]
pub struct ReadDeviceInfo;

impl ArrayInstruction for ReadDeviceInfo {
    const TAG: ArrayTag = ArrayTag::ReadDeviceInfo;
    type Response = DeviceInfo;
}
