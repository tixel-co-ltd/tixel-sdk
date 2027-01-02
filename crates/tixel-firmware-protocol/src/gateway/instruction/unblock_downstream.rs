use zerocopy::{FromBytes, Immutable, IntoBytes};

use crate::gateway::DOWNSTREAM_LINK_FLAG;

#[derive(Debug, Clone, Copy, IntoBytes, Immutable)]
#[repr(C)]
pub struct UnblockDownstream;

impl super::GatewayInstruction for UnblockDownstream {
    type Response = UnblockDownstreamResponse;

    fn tag() -> crate::gateway::Tag {
        crate::gateway::Tag::UnblockDownstream
    }
}

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, Immutable)]
#[repr(C)]
pub struct UnblockDownstreamResponse {
    pub flags: u8,
}

impl UnblockDownstreamResponse {
    pub fn new(downstream_link: bool) -> Self {
        Self {
            flags: if downstream_link {
                DOWNSTREAM_LINK_FLAG
            } else {
                0
            },
        }
    }

    pub fn downstream_link(&self) -> bool {
        self.flags & DOWNSTREAM_LINK_FLAG != 0
    }
}
