use bytes::{Bytes, BytesMut};
use tixel_protocol::{ARRAY_WRITE_BUF_MAX_CHUNK, WriteBufRequest};
use zerocopy::IntoBytes;

use crate::instruction::{Ack, Instruction, Tag};

pub struct ArrayWritePulseWidthBuf {
    pub offset: u32,
    pub data: Bytes,
}

impl ArrayWritePulseWidthBuf {
    pub const MAX_CHUNK_SIZE: usize = ARRAY_WRITE_BUF_MAX_CHUNK;

    pub fn new(offset: u32, data: Bytes) -> Self {
        debug_assert!(data.len() <= Self::MAX_CHUNK_SIZE);
        Self { offset, data }
    }
}

impl Instruction for ArrayWritePulseWidthBuf {
    type Response = Ack;

    fn tag() -> Tag {
        Tag::ArrayWritePulseWidthBuf
    }

    fn serialize(&self, buf: &mut BytesMut) {
        buf.extend_from_slice(WriteBufRequest::new(self.offset, self.data.len() as u16).as_bytes());
        buf.extend_from_slice(&self.data);
    }

    fn create_response(&self) -> Self::Response {
        Ack
    }
}
