use zerocopy::{Immutable, IntoBytes, Unaligned};

use crate::{
    FirmwareVersion,
    array::{ArrayInstruction, ArrayTag},
};

#[derive(Debug, Clone, Copy, IntoBytes, Immutable, Unaligned)]
#[repr(C)]
pub struct ReadFirmwareVersion;

impl ArrayInstruction for ReadFirmwareVersion {
    const TAG: ArrayTag = ArrayTag::ReadFirmwareVersion;
    type Response = FirmwareVersion;
}
