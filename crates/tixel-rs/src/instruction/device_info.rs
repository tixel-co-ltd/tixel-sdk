use bytes::BytesMut;
use std::vec::Vec;
use tixel_protocol::{ArrayDeviceInfo, BlockSlot, DeviceInfoResponse, LaneMap, LaneSlot};
use zerocopy::FromBytes;

use crate::instruction::{
    Instruction, Response, ResponseError, RxFrame, Tag, check_response_error,
};

pub struct ReadDeviceInfo;

pub struct ReadDeviceInfoResponse;

impl Instruction for ReadDeviceInfo {
    type Response = ReadDeviceInfoResponse;

    fn tag() -> Tag {
        Tag::ReadDeviceInfo
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        ReadDeviceInfoResponse
    }
}

impl Response for ReadDeviceInfoResponse {
    type Output = DeviceInfoResponse;

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, ResponseError> {
        check_response_error(&frame)?;
        DeviceInfoResponse::read_from_prefix(&frame.payload)
            .map(|(info, _)| info)
            .map_err(|_| ResponseError::InvalidResponse)
    }
}

pub type LaneDeviceInfo = LaneSlot<BlockSlot<ArrayDeviceInfo>>;

pub struct ArrayReadDeviceInfo;

pub struct ArrayReadDeviceInfoResponse;

impl Instruction for ArrayReadDeviceInfo {
    type Response = ArrayReadDeviceInfoResponse;

    fn tag() -> Tag {
        Tag::ArrayReadDeviceInfo
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        ArrayReadDeviceInfoResponse
    }
}

impl Response for ArrayReadDeviceInfoResponse {
    type Output = Vec<LaneDeviceInfo>;

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, ResponseError> {
        if frame.payload.is_empty() {
            check_response_error(&frame)?;
        }
        let (lanes, _) = <LaneMap<BlockSlot<ArrayDeviceInfo>>>::ref_from_prefix(&frame.payload)
            .map_err(|_| ResponseError::InvalidResponse)?;
        Ok(lanes.to_vec())
    }
}
