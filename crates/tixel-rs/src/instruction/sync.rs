use bytes::BytesMut;
use tixel_protocol::{EnableSyncAtWire, EnableSyncRequest, SyncStatus, SynchronizeResponse};
use zerocopy::{FromBytes, IntoBytes, TryFromBytes};

use crate::{
    instruction::HalError,
    instruction::RxFrame,
    instruction::{Ack, Instruction, Response, Tag, check_response_error},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnableSync {
    pub enabled: bool,
}

impl Instruction for EnableSync {
    type Response = Ack;

    fn tag() -> Tag {
        Tag::EnableSync
    }

    fn serialize(&self, buf: &mut BytesMut) {
        buf.extend_from_slice(EnableSyncRequest::new(self.enabled).as_bytes());
    }

    fn create_response(&self) -> Self::Response {
        Ack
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

pub(crate) struct GatewaySynchronize;

pub(crate) struct GatewaySynchronizeResponse;

impl Instruction for GatewaySynchronize {
    type Response = GatewaySynchronizeResponse;

    fn tag() -> Tag {
        Tag::Synchronize
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        GatewaySynchronizeResponse
    }
}

impl Response for GatewaySynchronizeResponse {
    type Output = SynchronizeResponse;

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        check_response_error(&frame)?;
        SynchronizeResponse::read_from_prefix(&frame.payload)
            .map(|(response, _)| response)
            .map_err(|_| HalError::InvalidResponse)
    }
}

pub struct EnableSyncAt {
    pub seconds: u64,
}

impl Instruction for EnableSyncAt {
    type Response = Ack;

    fn tag() -> Tag {
        Tag::EnableSyncAt
    }

    fn serialize(&self, buf: &mut BytesMut) {
        buf.extend_from_slice(EnableSyncAtWire::new(self.seconds).as_bytes());
    }

    fn create_response(&self) -> Self::Response {
        Ack
    }
}

pub struct ArrayRealign;

impl Instruction for ArrayRealign {
    type Response = Ack;

    fn tag() -> Tag {
        Tag::ArrayRealign
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        Ack
    }
}
