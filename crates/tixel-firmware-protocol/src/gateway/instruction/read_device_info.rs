use zerocopy::{Immutable, IntoBytes};

use super::GatewayInstruction;
use crate::gateway::{DeviceInfo, Tag};

#[derive(Debug, Clone, Copy, IntoBytes, Immutable)]
#[repr(C)]
pub struct ReadDeviceInfo;

impl GatewayInstruction for ReadDeviceInfo {
    type Response = DeviceInfo;

    fn tag() -> Tag {
        Tag::ReadDeviceInfo
    }
}
