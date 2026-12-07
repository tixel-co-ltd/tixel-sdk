use bytes::{Bytes, BytesMut};
use tixel_protocol::{
    CheckFirmwareBufRequest, FlashFirmwareRequest, GATEWAY_WRITE_BUF_MAX_CHUNK,
    WriteFirmwareBufRequest,
};
use zerocopy::IntoBytes;

use crate::{
    instruction::HalError,
    instruction::RxFrame,
    instruction::{Instruction, Response, Tag, check_response_error},
};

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

pub struct GatewayWriteFirmwareBufResponse;

impl Instruction for GatewayWriteFirmwareBuf {
    type Response = GatewayWriteFirmwareBufResponse;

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
        GatewayWriteFirmwareBufResponse
    }
}

impl Response for GatewayWriteFirmwareBufResponse {
    type Output = ();

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        check_response_error(&frame)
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

pub struct GatewayCheckFirmwareBufResponse;

impl Instruction for GatewayCheckFirmwareBuf {
    type Response = GatewayCheckFirmwareBufResponse;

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
        GatewayCheckFirmwareBufResponse
    }
}

impl Response for GatewayCheckFirmwareBufResponse {
    type Output = ();

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        check_response_error(&frame)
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

pub struct GatewayFlashFirmwareResponse;

impl Instruction for GatewayFlashFirmware {
    type Response = GatewayFlashFirmwareResponse;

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
        GatewayFlashFirmwareResponse
    }
}

impl Response for GatewayFlashFirmwareResponse {
    type Output = ();

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        check_response_error(&frame)
    }
}

pub struct GatewayUpdateFirmware;

pub struct GatewayUpdateFirmwareResponse;

impl Instruction for GatewayUpdateFirmware {
    type Response = GatewayUpdateFirmwareResponse;

    fn tag() -> Tag {
        Tag::GatewayUpdateFirmware
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        GatewayUpdateFirmwareResponse
    }
}

impl Response for GatewayUpdateFirmwareResponse {
    type Output = ();

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        check_response_error(&frame)
    }
}

pub struct GatewayCommitFirmwareUpdate;

pub struct GatewayCommitFirmwareUpdateResponse;

impl Instruction for GatewayCommitFirmwareUpdate {
    type Response = GatewayCommitFirmwareUpdateResponse;

    fn tag() -> Tag {
        Tag::GatewayCommitFirmwareUpdate
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        GatewayCommitFirmwareUpdateResponse
    }
}

impl Response for GatewayCommitFirmwareUpdateResponse {
    type Output = ();

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        check_response_error(&frame)
    }
}
