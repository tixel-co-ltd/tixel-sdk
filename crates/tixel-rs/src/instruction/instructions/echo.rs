use bytes::Bytes;

use crate::instruction::{Instruction, Response, Tag, check_response_error};

pub struct Echo {
    data: Bytes,
}

pub struct EchoResponse;

impl Echo {
    pub fn new(data: Bytes) -> Self {
        Self { data }
    }
}

impl Instruction for Echo {
    type Response = EchoResponse;

    fn tag() -> Tag {
        Tag::Echo
    }

    fn serialize(&self, buf: &mut bytes::BytesMut) {
        buf.extend_from_slice(&self.data);
    }

    fn create_response(&self) -> Self::Response {
        EchoResponse
    }
}

impl Response for EchoResponse {
    type Output = Bytes;

    fn deserialize(
        &mut self,
        frame: crate::instruction::RxFrame,
    ) -> Result<Self::Output, crate::instruction::HalError> {
        check_response_error(&frame)?;
        Ok(frame.payload)
    }
}
