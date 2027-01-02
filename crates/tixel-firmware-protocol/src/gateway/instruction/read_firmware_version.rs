use zerocopy::{Immutable, IntoBytes};

use super::GatewayInstruction;
use crate::{FirmwareVersion, gateway::Tag};

#[derive(Debug, Clone, Copy, IntoBytes, Immutable)]
#[repr(C)]
pub struct ReadFirmwareVersion;

impl GatewayInstruction for ReadFirmwareVersion {
    type Response = FirmwareVersion;

    fn tag() -> Tag {
        Tag::ReadFirmwareVersion
    }
}
