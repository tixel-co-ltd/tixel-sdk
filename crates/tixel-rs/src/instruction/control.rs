use bytes::{Bytes, BytesMut};

use crate::instruction::{Ack, Instruction, Response, Tag, check_response_error};

pub struct GatewayReboot;

impl Instruction for GatewayReboot {
    type Response = Ack;

    fn tag() -> Tag {
        Tag::GatewayReboot
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        Ack
    }
}

pub struct GatewayResetArray;

impl Instruction for GatewayResetArray {
    type Response = Ack;

    fn tag() -> Tag {
        Tag::GatewayResetArray
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        Ack
    }
}

pub struct ReleaseFailsafe;

impl Instruction for ReleaseFailsafe {
    type Response = Ack;

    fn tag() -> Tag {
        Tag::ReleaseFailsafe
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        Ack
    }
}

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
    ) -> Result<Self::Output, crate::instruction::ResponseError> {
        check_response_error(&frame)?;
        Ok(frame.payload)
    }
}
