use tixel_protocol::AssignIdRequest;
use zerocopy::IntoBytes;

use crate::instruction::{Instruction, Response, Tag, check_response_error};

pub(crate) struct AssignId {
    pub unit_id: u8,
}

pub(crate) struct AssignIdResponse;

impl Instruction for AssignId {
    type Response = AssignIdResponse;

    fn tag() -> Tag {
        Tag::AssignId
    }

    fn serialize(&self, buf: &mut bytes::BytesMut) {
        buf.extend_from_slice(
            AssignIdRequest {
                unit_id: self.unit_id,
            }
            .as_bytes(),
        );
    }

    fn create_response(&self) -> Self::Response {
        AssignIdResponse
    }
}

impl Response for AssignIdResponse {
    type Output = ();

    fn deserialize(
        &mut self,
        frame: crate::instruction::RxFrame,
    ) -> Result<Self::Output, crate::instruction::HalError> {
        check_response_error(&frame)
    }
}
