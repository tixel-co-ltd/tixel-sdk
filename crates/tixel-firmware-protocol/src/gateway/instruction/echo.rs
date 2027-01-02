use zerocopy::{Immutable, IntoBytes};

use super::GatewayInstruction;
use crate::gateway::Tag;

#[derive(Debug, Clone, Copy, IntoBytes, Immutable)]
#[repr(C)]
pub struct Echo<const N: usize>(pub [u8; N]);

impl<const N: usize> GatewayInstruction for Echo<N> {
    type Response = [u8; N];

    fn tag() -> Tag {
        Tag::Echo
    }
}
