use zerocopy::{FromBytes, Immutable, IntoBytes};

use crate::gateway::{DOWNSTREAM_BLOCKED_FLAG, DOWNSTREAM_LINK_FLAG};

#[derive(Debug, Clone, Copy, IntoBytes, Immutable)]
#[repr(C)]
pub struct ReadLinkStatus;

impl super::GatewayInstruction for ReadLinkStatus {
    type Response = ReadLinkStatusResponse;

    fn tag() -> crate::gateway::Tag {
        crate::gateway::Tag::ReadLinkStatus
    }
}

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, Immutable)]
#[repr(C)]
pub struct ReadLinkStatusResponse {
    unit_id: u8,
    flags: u8,
}

impl ReadLinkStatusResponse {
    pub fn new(unit_id: u8, downstream_link: bool, downstream_blocked: bool) -> Self {
        let mut flags = 0;
        if downstream_link {
            flags |= DOWNSTREAM_LINK_FLAG;
        }
        if downstream_blocked {
            flags |= DOWNSTREAM_BLOCKED_FLAG;
        }
        Self { unit_id, flags }
    }

    pub fn unit_id(&self) -> u8 {
        self.unit_id
    }

    pub const fn downstream_link(&self) -> bool {
        self.flags & DOWNSTREAM_LINK_FLAG != 0
    }

    pub const fn downstream_blocked(&self) -> bool {
        self.flags & DOWNSTREAM_BLOCKED_FLAG != 0
    }
}
