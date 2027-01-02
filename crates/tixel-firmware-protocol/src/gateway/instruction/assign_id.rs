use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout};

#[derive(Debug, Clone, Copy, IntoBytes, FromBytes, KnownLayout, Immutable)]
#[repr(C)]
pub struct AssignId {
    pub unit_id: u8,
}

impl super::GatewayInstruction for AssignId {
    type Response = AssignIdResponse;

    fn tag() -> crate::gateway::Tag {
        crate::gateway::Tag::AssignId
    }
}

#[derive(Debug, Clone, Copy, FromBytes)]
#[repr(C)]
pub struct AssignIdResponse;
