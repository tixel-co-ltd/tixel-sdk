use tixel_protocol::DownstreamFlagsResponse;
use zerocopy::FromBytes;

use crate::{
    instruction::HalError,
    instruction::{Instruction, Response, Tag, check_response_error},
};

pub(crate) struct UnblockDownstream;

pub(crate) struct UnblockDownstreamResponse;

#[derive(Debug, Clone, Copy)]
pub(crate) struct UnblockDownstreamOutput {
    pub downstream_link: bool,
}

impl Instruction for UnblockDownstream {
    type Response = UnblockDownstreamResponse;

    fn tag() -> Tag {
        Tag::UnblockDownstream
    }

    fn serialize(&self, _: &mut bytes::BytesMut) {}

    fn create_response(&self) -> Self::Response {
        UnblockDownstreamResponse
    }
}

impl Response for UnblockDownstreamResponse {
    type Output = UnblockDownstreamOutput;

    fn deserialize(
        &mut self,
        frame: crate::instruction::RxFrame,
    ) -> Result<Self::Output, HalError> {
        check_response_error(&frame)?;
        let (flags, _) = DownstreamFlagsResponse::ref_from_prefix(&frame.payload)
            .map_err(|_| HalError::InvalidResponse)?;
        Ok(UnblockDownstreamOutput {
            downstream_link: flags.downstream_link(),
        })
    }
}
