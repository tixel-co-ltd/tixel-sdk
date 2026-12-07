use crate::instruction::{Instruction, Response, Tag, check_response_error};

pub(crate) struct ResetId;

pub(crate) struct ResetIdResponse;

impl Instruction for ResetId {
    type Response = ResetIdResponse;

    fn tag() -> Tag {
        Tag::ResetId
    }

    fn serialize(&self, _buf: &mut bytes::BytesMut) {}

    fn create_response(&self) -> Self::Response {
        ResetIdResponse
    }
}

impl Response for ResetIdResponse {
    type Output = ();

    fn deserialize(
        &mut self,
        frame: crate::instruction::RxFrame,
    ) -> Result<Self::Output, crate::instruction::HalError> {
        check_response_error(&frame)
    }
}
