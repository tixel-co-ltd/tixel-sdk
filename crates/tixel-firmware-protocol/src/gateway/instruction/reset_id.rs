use zerocopy::{FromBytes, Immutable, IntoBytes};

#[derive(Debug, Clone, Copy, IntoBytes, Immutable)]
#[repr(C)]
pub struct ResetId;

impl super::GatewayInstruction for ResetId {
    type Response = ResetIdResponse;

    fn tag() -> crate::gateway::Tag {
        crate::gateway::Tag::ResetId
    }
}

#[derive(Debug, Clone, Copy, FromBytes)]
#[repr(C)]
pub struct ResetIdResponse;
