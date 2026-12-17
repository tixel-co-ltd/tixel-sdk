use bytes::{Bytes, BytesMut};

use crate::{
    instruction::ResponseError,
    instruction::RxFrame,
    instruction::{Instruction, Response, Tag, check_response_error},
};

pub struct ArrayWriteOutputMask {
    pub data: Bytes,
}

pub struct ArrayWriteOutputMaskResponse;

impl Instruction for ArrayWriteOutputMask {
    type Response = ArrayWriteOutputMaskResponse;

    fn tag() -> Tag {
        Tag::ArrayWriteOutputMask
    }

    fn serialize(&self, buf: &mut BytesMut) {
        buf.extend_from_slice(&self.data);
    }

    fn create_response(&self) -> Self::Response {
        ArrayWriteOutputMaskResponse
    }
}

impl Response for ArrayWriteOutputMaskResponse {
    type Output = ();

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, ResponseError> {
        check_response_error(&frame)
    }
}
