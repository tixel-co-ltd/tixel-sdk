use core::net::Ipv6Addr;

use crate::{
    instruction::HalError,
    instruction::{Instruction, Response, Tag, check_response_error},
};

pub(crate) struct Discover;

pub(crate) struct DiscoverResponse;

impl Instruction for Discover {
    type Response = DiscoverResponse;

    fn tag() -> Tag {
        Tag::Discover
    }

    fn serialize(&self, _buf: &mut bytes::BytesMut) {}

    fn create_response(&self) -> Self::Response {
        DiscoverResponse
    }
}

impl Response for DiscoverResponse {
    type Output = Ipv6Addr;

    fn deserialize(
        &mut self,
        frame: crate::instruction::RxFrame,
    ) -> Result<Self::Output, HalError> {
        check_response_error(&frame)?;
        Ok(frame.src_addr)
    }
}
