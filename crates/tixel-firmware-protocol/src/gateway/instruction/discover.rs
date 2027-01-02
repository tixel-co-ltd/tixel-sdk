use zerocopy::{FromBytes, Immutable, IntoBytes};

#[derive(Debug, Clone, Copy, IntoBytes, Immutable)]
#[repr(C)]
pub struct Discover;

impl super::GatewayInstruction for Discover {
    type Response = DiscoverResponse;

    fn tag() -> crate::gateway::Tag {
        crate::gateway::Tag::Discover
    }
}

#[derive(Debug, Clone, Copy, FromBytes)]
#[repr(C)]
pub struct DiscoverResponse;
