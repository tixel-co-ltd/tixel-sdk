use std::vec::Vec;

use bytes::{Bytes, BytesMut};
use tixel_protocol::{
    ARRAY_WRITE_BUF_MAX_CHUNK, CheckFirmwareBufRequest, FlashFirmwareRequest,
    GATEWAY_WRITE_BUF_MAX_CHUNK, WriteFirmwareBufRequest,
};
use tixel_rs_core::protocol::FirmwareVersion;
use zerocopy::{FromBytes, IntoBytes};

use crate::instruction::{
    Ack, Instruction, Response, ResponseError, RxFrame, Tag, check_response_error,
};

pub struct ReadFirmwareVersion;

pub struct ReadFirmwareVersionResponse;

impl Instruction for ReadFirmwareVersion {
    type Response = ReadFirmwareVersionResponse;

    fn tag() -> Tag {
        Tag::ReadFirmwareVersion
    }

    fn serialize(&self, _buf: &mut bytes::BytesMut) {}

    fn create_response(&self) -> Self::Response {
        ReadFirmwareVersionResponse
    }
}

impl Response for ReadFirmwareVersionResponse {
    type Output = FirmwareVersion;

    fn deserialize(
        &mut self,
        frame: crate::instruction::RxFrame,
    ) -> Result<Self::Output, crate::instruction::ResponseError> {
        check_response_error(&frame)?;
        FirmwareVersion::read_from_prefix(&frame.payload)
            .map(|(version, _)| version)
            .map_err(|_| crate::instruction::ResponseError::InvalidResponse)
    }
}

pub struct ArrayReadFirmwareVersion;

pub struct ArrayReadFirmwareVersionResponse;

impl Instruction for ArrayReadFirmwareVersion {
    type Response = ArrayReadFirmwareVersionResponse;

    fn tag() -> Tag {
        Tag::ArrayReadFirmwareVersion
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        ArrayReadFirmwareVersionResponse
    }
}

impl Response for ArrayReadFirmwareVersionResponse {
    type Output = Vec<FirmwareVersion>;

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, ResponseError> {
        check_response_error(&frame)?;
        if frame.payload.is_empty()
            || !frame
                .payload
                .len()
                .is_multiple_of(size_of::<FirmwareVersion>())
        {
            return Err(ResponseError::InvalidResponse);
        }
        frame
            .payload
            .as_chunks::<{ size_of::<FirmwareVersion>() }>()
            .0
            .iter()
            .map(|c| {
                FirmwareVersion::read_from_bytes(c).map_err(|_| ResponseError::InvalidResponse)
            })
            .collect()
    }
}

pub struct ArrayWriteFirmwareBuf {
    pub offset: u32,
    pub data: Bytes,
}

impl ArrayWriteFirmwareBuf {
    pub const MAX_CHUNK_SIZE: usize = ARRAY_WRITE_BUF_MAX_CHUNK;

    pub fn new(offset: u32, data: Bytes) -> Self {
        debug_assert!(data.len() <= Self::MAX_CHUNK_SIZE);
        Self { offset, data }
    }
}

impl Instruction for ArrayWriteFirmwareBuf {
    type Response = Ack;

    fn tag() -> Tag {
        Tag::ArrayWriteFirmwareBuf
    }

    fn serialize(&self, buf: &mut BytesMut) {
        buf.extend_from_slice(
            WriteFirmwareBufRequest::new(self.offset, self.data.len() as u16).as_bytes(),
        );
        buf.extend_from_slice(&self.data);
    }

    fn create_response(&self) -> Self::Response {
        Ack
    }
}

pub struct ArrayCheckFirmwareBuf {
    pub expected_crc: u32,
}

impl ArrayCheckFirmwareBuf {
    pub fn new(expected_crc: u32) -> Self {
        Self { expected_crc }
    }
}

impl Instruction for ArrayCheckFirmwareBuf {
    type Response = Ack;

    fn tag() -> Tag {
        Tag::ArrayCheckFirmwareBuf
    }

    fn serialize(&self, buf: &mut BytesMut) {
        buf.extend_from_slice(
            CheckFirmwareBufRequest {
                expected_crc: self.expected_crc.into(),
            }
            .as_bytes(),
        );
    }

    fn create_response(&self) -> Self::Response {
        Ack
    }
}

pub struct ArrayFlashFirmware {
    pub flash_offset: u32,
}

impl ArrayFlashFirmware {
    pub fn new(flash_offset: u32) -> Self {
        Self { flash_offset }
    }
}

impl Instruction for ArrayFlashFirmware {
    type Response = Ack;

    fn tag() -> Tag {
        Tag::ArrayFlashFirmware
    }

    fn serialize(&self, buf: &mut BytesMut) {
        buf.extend_from_slice(
            FlashFirmwareRequest {
                offset: self.flash_offset.into(),
            }
            .as_bytes(),
        );
    }

    fn create_response(&self) -> Self::Response {
        Ack
    }
}

pub struct ArrayUpdateFirmware;

impl Instruction for ArrayUpdateFirmware {
    type Response = Ack;

    fn tag() -> Tag {
        Tag::ArrayUpdateFirmware
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        Ack
    }
}

pub struct ArrayCommitFirmwareUpdate;

impl Instruction for ArrayCommitFirmwareUpdate {
    type Response = Ack;

    fn tag() -> Tag {
        Tag::ArrayCommitFirmwareUpdate
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        Ack
    }
}

pub struct ArrayInit;

impl Instruction for ArrayInit {
    type Response = Ack;

    fn tag() -> Tag {
        Tag::ArrayInit
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        Ack
    }
}

pub struct GatewayWriteFirmwareBuf {
    pub offset: u32,
    pub data: Bytes,
}

impl GatewayWriteFirmwareBuf {
    pub const MAX_CHUNK_SIZE: usize = GATEWAY_WRITE_BUF_MAX_CHUNK;

    pub fn new(offset: u32, data: Bytes) -> Self {
        debug_assert!(data.len() <= Self::MAX_CHUNK_SIZE);
        Self { offset, data }
    }
}

impl Instruction for GatewayWriteFirmwareBuf {
    type Response = Ack;

    fn tag() -> Tag {
        Tag::GatewayWriteFirmwareBuf
    }

    fn serialize(&self, buf: &mut BytesMut) {
        buf.extend_from_slice(
            WriteFirmwareBufRequest::new(self.offset, self.data.len() as u16).as_bytes(),
        );
        buf.extend_from_slice(&self.data);
    }

    fn create_response(&self) -> Self::Response {
        Ack
    }
}

pub struct GatewayCheckFirmwareBuf {
    pub expected_crc: u32,
}

impl GatewayCheckFirmwareBuf {
    pub fn new(expected_crc: u32) -> Self {
        Self { expected_crc }
    }
}

impl Instruction for GatewayCheckFirmwareBuf {
    type Response = Ack;

    fn tag() -> Tag {
        Tag::GatewayCheckFirmwareBuf
    }

    fn serialize(&self, buf: &mut BytesMut) {
        buf.extend_from_slice(
            CheckFirmwareBufRequest {
                expected_crc: self.expected_crc.into(),
            }
            .as_bytes(),
        );
    }

    fn create_response(&self) -> Self::Response {
        Ack
    }
}

pub struct GatewayFlashFirmware {
    pub flash_offset: u32,
}

impl GatewayFlashFirmware {
    pub fn new(flash_offset: u32) -> Self {
        Self { flash_offset }
    }
}

impl Instruction for GatewayFlashFirmware {
    type Response = Ack;

    fn tag() -> Tag {
        Tag::GatewayFlashFirmware
    }

    fn serialize(&self, buf: &mut BytesMut) {
        buf.extend_from_slice(
            FlashFirmwareRequest {
                offset: self.flash_offset.into(),
            }
            .as_bytes(),
        );
    }

    fn create_response(&self) -> Self::Response {
        Ack
    }
}

pub struct GatewayUpdateFirmware;

impl Instruction for GatewayUpdateFirmware {
    type Response = Ack;

    fn tag() -> Tag {
        Tag::GatewayUpdateFirmware
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        Ack
    }
}

pub struct GatewayCommitFirmwareUpdate;

impl Instruction for GatewayCommitFirmwareUpdate {
    type Response = Ack;

    fn tag() -> Tag {
        Tag::GatewayCommitFirmwareUpdate
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        Ack
    }
}
