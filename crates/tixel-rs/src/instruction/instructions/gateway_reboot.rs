use bytes::BytesMut;

use crate::{
    instruction::HalError,
    instruction::RxFrame,
    instruction::{Instruction, Response, Tag, check_response_error},
};

pub struct GatewayReboot;

pub struct GatewayRebootResponse;

impl Instruction for GatewayReboot {
    type Response = GatewayRebootResponse;

    fn tag() -> Tag {
        Tag::GatewayReboot
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        GatewayRebootResponse
    }
}

impl Response for GatewayRebootResponse {
    type Output = ();

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        check_response_error(&frame)
    }
}
