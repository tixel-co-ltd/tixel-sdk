use bytes::BytesMut;

use crate::{
    instruction::HalError,
    instruction::RxFrame,
    instruction::{Instruction, Response, Tag, check_response_error},
};

pub struct GatewayResetArray;

pub struct GatewayResetArrayResponse;

impl Instruction for GatewayResetArray {
    type Response = GatewayResetArrayResponse;

    fn tag() -> Tag {
        Tag::GatewayResetArray
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        GatewayResetArrayResponse
    }
}

impl Response for GatewayResetArrayResponse {
    type Output = ();

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        check_response_error(&frame)
    }
}
