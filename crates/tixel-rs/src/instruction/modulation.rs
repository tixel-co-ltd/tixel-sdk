use bytes::{Bytes, BytesMut};
use tixel_protocol::{
    ARRAY_WRITE_BUF_MAX_CHUNK, ConfigModulationRequest, ModulationBank, WriteBufRequest,
};
use zerocopy::IntoBytes;

use crate::instruction::{Ack, Instruction, Tag};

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

impl Instruction for ArrayWriteModulationBuf {
    type Response = Ack;

    fn tag() -> Tag {
        Tag::ArrayWriteModulationBuf
    }

    fn serialize(&self, buf: &mut BytesMut) {
        buf.extend_from_slice(WriteBufRequest::new(self.offset, self.data.len() as u16).as_bytes());
        buf.extend_from_slice(&self.data);
    }

    fn create_response(&self) -> Self::Response {
        Ack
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

impl Instruction for ArrayConfigModulation {
    type Response = Ack;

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
        Ack
    }
}
