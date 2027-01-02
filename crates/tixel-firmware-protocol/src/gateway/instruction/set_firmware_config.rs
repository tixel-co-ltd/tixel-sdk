use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout};

use super::GatewayInstruction;
use crate::{array::UartConfig, gateway::Tag};

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout)]
#[repr(C)]
pub struct SetFirmwareConfig {
    pub uart: UartConfig,
}

impl GatewayInstruction for SetFirmwareConfig {
    type Response = ();

    fn tag() -> Tag {
        Tag::SetFirmwareConfig
    }
}
