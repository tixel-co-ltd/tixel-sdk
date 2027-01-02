use zerocopy::{FromBytes, Immutable, IntoBytes};

use super::GatewayInstruction;
use crate::gateway::Tag;

#[derive(Debug, Clone, Copy, IntoBytes, Immutable)]
#[repr(C)]
pub struct ReadFailsafe;

impl GatewayInstruction for ReadFailsafe {
    type Response = ReadFailsafeResponse;

    fn tag() -> Tag {
        Tag::ReadFailsafe
    }
}

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, Immutable)]
#[repr(C)]
pub struct ReadFailsafeResponse {
    tripped: u8,
}

impl ReadFailsafeResponse {
    pub fn new(tripped: bool) -> Self {
        Self {
            tripped: tripped.into(),
        }
    }

    pub const fn tripped(&self) -> bool {
        self.tripped != 0
    }
}
