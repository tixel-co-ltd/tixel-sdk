use bytes::BytesMut;

use crate::{
    instruction::HalError,
    instruction::RxFrame,
    instruction::{Instruction, Response, Tag, check_response_error},
};

pub struct ReleaseFailsafe;

pub struct ReleaseFailsafeResponse;

impl Instruction for ReleaseFailsafe {
    type Response = ReleaseFailsafeResponse;

    fn tag() -> Tag {
        Tag::ReleaseFailsafe
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        ReleaseFailsafeResponse
    }
}

impl Response for ReleaseFailsafeResponse {
    type Output = ();

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        check_response_error(&frame)
    }
}
