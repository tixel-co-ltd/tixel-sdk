use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, little_endian::U32};

use super::GatewayInstruction;
use crate::gateway::Tag;

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout)]
#[repr(C)]
pub struct ConfigFailsafe {
    pub host_timeout_ms: U32,
    pub sync_timeout_ms: U32,
}

impl GatewayInstruction for ConfigFailsafe {
    type Response = ();

    fn tag() -> Tag {
        Tag::ConfigFailsafe
    }
}
