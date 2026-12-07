use alloc::vec::Vec;
use bytes::{Bytes, BytesMut};
use tixel_protocol::{
    ARRAY_WRITE_BUF_MAX_CHUNK, CheckFirmwareBufRequest, FlashFirmwareRequest,
    WriteFirmwareBufRequest,
};
use tixel_rs_core::protocol::FirmwareVersion;
use zerocopy::FromBytes;
use zerocopy::IntoBytes;

use crate::{
    instruction::HalError,
    instruction::RxFrame,
    instruction::{Instruction, Response, Tag, check_response_error},
};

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

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        check_response_error(&frame)?;
        if frame.payload.is_empty()
            || !frame
                .payload
                .len()
                .is_multiple_of(size_of::<FirmwareVersion>())
        {
            return Err(HalError::InvalidResponse);
        }
        frame
            .payload
            .as_chunks::<{ size_of::<FirmwareVersion>() }>()
            .0
            .iter()
            .map(|c| FirmwareVersion::read_from_bytes(c).map_err(|_| HalError::InvalidResponse))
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

pub struct ArrayWriteFirmwareBufResponse;

impl Instruction for ArrayWriteFirmwareBuf {
    type Response = ArrayWriteFirmwareBufResponse;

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
        ArrayWriteFirmwareBufResponse
    }
}

impl Response for ArrayWriteFirmwareBufResponse {
    type Output = ();

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        check_response_error(&frame)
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

pub struct ArrayCheckFirmwareBufResponse;

impl Instruction for ArrayCheckFirmwareBuf {
    type Response = ArrayCheckFirmwareBufResponse;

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
        ArrayCheckFirmwareBufResponse
    }
}

impl Response for ArrayCheckFirmwareBufResponse {
    type Output = ();

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        check_response_error(&frame)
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

pub struct ArrayFlashFirmwareResponse;

impl Instruction for ArrayFlashFirmware {
    type Response = ArrayFlashFirmwareResponse;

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
        ArrayFlashFirmwareResponse
    }
}

impl Response for ArrayFlashFirmwareResponse {
    type Output = ();

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        check_response_error(&frame)
    }
}

pub struct ArrayUpdateFirmware;

pub struct ArrayUpdateFirmwareResponse;

impl Instruction for ArrayUpdateFirmware {
    type Response = ArrayUpdateFirmwareResponse;

    fn tag() -> Tag {
        Tag::ArrayUpdateFirmware
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        ArrayUpdateFirmwareResponse
    }
}

impl Response for ArrayUpdateFirmwareResponse {
    type Output = ();

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        check_response_error(&frame)
    }
}

pub struct ArrayCommitFirmwareUpdate;

pub struct ArrayCommitFirmwareUpdateResponse;

impl Instruction for ArrayCommitFirmwareUpdate {
    type Response = ArrayCommitFirmwareUpdateResponse;

    fn tag() -> Tag {
        Tag::ArrayCommitFirmwareUpdate
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        ArrayCommitFirmwareUpdateResponse
    }
}

impl Response for ArrayCommitFirmwareUpdateResponse {
    type Output = ();

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        check_response_error(&frame)
    }
}

pub struct ArrayInit;

pub struct ArrayInitResponse;

impl Instruction for ArrayInit {
    type Response = ArrayInitResponse;

    fn tag() -> Tag {
        Tag::ArrayInit
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        ArrayInitResponse
    }
}

impl Response for ArrayInitResponse {
    type Output = ();

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        check_response_error(&frame)
    }
}
