use tixel_rs_core::protocol::FirmwareVersion;
use zerocopy::FromBytes;

use crate::instruction::{Instruction, Response, Tag, check_response_error};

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
    ) -> Result<Self::Output, crate::instruction::HalError> {
        check_response_error(&frame)?;
        FirmwareVersion::read_from_prefix(&frame.payload)
            .map(|(version, _)| version)
            .map_err(|_| crate::instruction::HalError::InvalidResponse)
    }
}
