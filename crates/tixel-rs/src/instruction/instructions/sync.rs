use bytes::BytesMut;
use tixel_protocol::{EnableSyncAtWire, EnableSyncRequest, SyncStatus};
use zerocopy::{IntoBytes, TryFromBytes};

use crate::{
    instruction::HalError,
    instruction::RxFrame,
    instruction::{Instruction, Response, Tag, check_response_error},
};

pub struct EnableSync {
    pub enabled: bool,
}

pub struct EnableSyncResponse;

impl Instruction for EnableSync {
    type Response = EnableSyncResponse;

    fn tag() -> Tag {
        Tag::EnableSync
    }

    fn serialize(&self, buf: &mut BytesMut) {
        buf.extend_from_slice(EnableSyncRequest::new(self.enabled).as_bytes());
    }

    fn create_response(&self) -> Self::Response {
        EnableSyncResponse
    }
}

impl Response for EnableSyncResponse {
    type Output = ();

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        check_response_error(&frame)
    }
}

pub struct ReadSyncStatus;

pub struct ReadSyncStatusResponse;

impl Instruction for ReadSyncStatus {
    type Response = ReadSyncStatusResponse;

    fn tag() -> Tag {
        Tag::ReadSyncStatus
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        ReadSyncStatusResponse
    }
}

impl Response for ReadSyncStatusResponse {
    type Output = SyncStatus;

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        check_response_error(&frame)?;
        let (status, _) = SyncStatus::try_ref_from_prefix(&frame.payload)
            .map_err(|_| HalError::InvalidResponse)?;
        Ok(*status)
    }
}

pub struct EnableSyncAt {
    pub seconds: u64,
}

pub struct EnableSyncAtResponse;

impl Instruction for EnableSyncAt {
    type Response = EnableSyncAtResponse;

    fn tag() -> Tag {
        Tag::EnableSyncAt
    }

    fn serialize(&self, buf: &mut BytesMut) {
        buf.extend_from_slice(EnableSyncAtWire::new(self.seconds).as_bytes());
    }

    fn create_response(&self) -> Self::Response {
        EnableSyncAtResponse
    }
}

impl Response for EnableSyncAtResponse {
    type Output = ();

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        check_response_error(&frame)
    }
}

pub struct ArrayRealign;

pub struct ArrayRealignResponse;

impl Instruction for ArrayRealign {
    type Response = ArrayRealignResponse;

    fn tag() -> Tag {
        Tag::ArrayRealign
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        ArrayRealignResponse
    }
}

impl Response for ArrayRealignResponse {
    type Output = ();

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        check_response_error(&frame)
    }
}
