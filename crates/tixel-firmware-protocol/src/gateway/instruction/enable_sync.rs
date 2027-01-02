use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout};

use super::GatewayInstruction;
use crate::gateway::Tag;

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout)]
#[repr(C)]
pub struct EnableSync {
    enabled: u8,
}

impl EnableSync {
    pub const fn new(enabled: bool) -> Self {
        Self {
            enabled: enabled as u8,
        }
    }

    pub const fn enabled(&self) -> bool {
        self.enabled != 0
    }
}

impl GatewayInstruction for EnableSync {
    type Response = ();

    fn tag() -> Tag {
        Tag::EnableSync
    }
}
