use bytes::{Bytes, BytesMut};
use tixel_protocol::{
    ARRAY_WRITE_BUF_MAX_CHUNK, ConfigModulationRequest, ModulationBank, WriteBufRequest,
};
use zerocopy::IntoBytes;

use crate::{
    instruction::HalError,
    instruction::RxFrame,
    instruction::{Instruction, Response, Tag, check_response_error},
};

pub struct ArrayWriteModulationBuf {
    pub offset: u32,
    pub data: Bytes,
}

impl ArrayWriteModulationBuf {
    pub const MAX_CHUNK_SIZE: usize = ARRAY_WRITE_BUF_MAX_CHUNK;

    pub fn new(offset: u32, data: Bytes) -> Self {
        debug_assert!(data.len() <= Self::MAX_CHUNK_SIZE);
        Self { offset, data }
    }
}

pub struct ArrayWriteModulationBufResponse;

impl Instruction for ArrayWriteModulationBuf {
    type Response = ArrayWriteModulationBufResponse;

    fn tag() -> Tag {
        Tag::ArrayWriteModulationBuf
    }

    fn serialize(&self, buf: &mut BytesMut) {
        buf.extend_from_slice(WriteBufRequest::new(self.offset, self.data.len() as u16).as_bytes());
        buf.extend_from_slice(&self.data);
    }

    fn create_response(&self) -> Self::Response {
        ArrayWriteModulationBufResponse
    }
}

impl Response for ArrayWriteModulationBufResponse {
    type Output = ();

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        check_response_error(&frame)
    }
}

pub struct ArrayConfigModulation {
    pub bank: ModulationBank,
    pub size: u16,
    pub divider: u16,
    pub rep: u16,
}

impl ArrayConfigModulation {
    pub fn new(size: u16, divider: u16) -> Self {
        Self {
            bank: ModulationBank::B0,
            size,
            divider,
            rep: 0,
        }
    }
}

pub struct ArrayConfigModulationResponse;

impl Instruction for ArrayConfigModulation {
    type Response = ArrayConfigModulationResponse;

    fn tag() -> Tag {
        Tag::ArrayConfigModulation
    }

    fn serialize(&self, buf: &mut BytesMut) {
        buf.extend_from_slice(
            ConfigModulationRequest {
                bank: self.bank,
                reserved: 0,
                size: self.size.into(),
                divider: self.divider.into(),
                rep: self.rep.into(),
            }
            .as_bytes(),
        );
    }

    fn create_response(&self) -> Self::Response {
        ArrayConfigModulationResponse
    }
}

impl Response for ArrayConfigModulationResponse {
    type Output = ();

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        check_response_error(&frame)
    }
}
