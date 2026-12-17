use std::net::Ipv6Addr;

use tixel_protocol::{AssignIdRequest, DownstreamFlagsResponse, UnitInfoResponse};
use zerocopy::{FromBytes, IntoBytes};

use crate::instruction::{Ack, Instruction, Response, ResponseError, Tag, check_response_error};

pub(crate) struct Discover;

pub(crate) struct DiscoverResponse;

impl Instruction for Discover {
    type Response = DiscoverResponse;

    fn tag() -> Tag {
        Tag::Discover
    }

    fn serialize(&self, _buf: &mut bytes::BytesMut) {}

    fn create_response(&self) -> Self::Response {
        DiscoverResponse
    }
}

impl Response for DiscoverResponse {
    type Output = Ipv6Addr;

    fn deserialize(
        &mut self,
        frame: crate::instruction::RxFrame,
    ) -> Result<Self::Output, ResponseError> {
        check_response_error(&frame)?;
        Ok(frame.src_addr)
    }
}

pub(crate) struct AssignId {
    pub unit_id: u8,
}

impl Instruction for AssignId {
    type Response = Ack;

    fn tag() -> Tag {
        Tag::AssignId
    }

    fn serialize(&self, buf: &mut bytes::BytesMut) {
        buf.extend_from_slice(
            AssignIdRequest {
                unit_id: self.unit_id,
            }
            .as_bytes(),
        );
    }

    fn create_response(&self) -> Self::Response {
        Ack
    }
}

pub(crate) struct ResetId;

impl Instruction for ResetId {
    type Response = Ack;

    fn tag() -> Tag {
        Tag::ResetId
    }

    fn serialize(&self, _buf: &mut bytes::BytesMut) {}

    fn create_response(&self) -> Self::Response {
        Ack
    }
}

pub struct ReadUnitInfo;

pub struct ReadUnitInfoResponse;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadUnitInfoOutput {
    pub unit_id: u8,
    pub addr: Ipv6Addr,
    pub downstream_link: bool,
    pub downstream_blocked: bool,
    pub failsafe: bool,
}

impl Instruction for ReadUnitInfo {
    type Response = ReadUnitInfoResponse;

    fn tag() -> Tag {
        Tag::ReadUnitInfo
    }

    fn serialize(&self, _: &mut bytes::BytesMut) {}

    fn create_response(&self) -> Self::Response {
        ReadUnitInfoResponse
    }
}

impl Response for ReadUnitInfoResponse {
    type Output = ReadUnitInfoOutput;

    fn deserialize(
        &mut self,
        frame: crate::instruction::RxFrame,
    ) -> Result<Self::Output, ResponseError> {
        check_response_error(&frame)?;
        let (info, _) = UnitInfoResponse::ref_from_prefix(&frame.payload)
            .map_err(|_| ResponseError::InvalidResponse)?;
        Ok(ReadUnitInfoOutput {
            unit_id: info.unit_id,
            addr: frame.src_addr,
            downstream_link: info.downstream_link(),
            downstream_blocked: info.downstream_blocked(),
            failsafe: info.failsafe(),
        })
    }
}

pub(crate) struct UnblockDownstream;

pub(crate) struct UnblockDownstreamResponse;

#[derive(Debug, Clone, Copy)]
pub(crate) struct UnblockDownstreamOutput {
    pub downstream_link: bool,
}

impl Instruction for UnblockDownstream {
    type Response = UnblockDownstreamResponse;

    fn tag() -> Tag {
        Tag::UnblockDownstream
    }

    fn serialize(&self, _: &mut bytes::BytesMut) {}

    fn create_response(&self) -> Self::Response {
        UnblockDownstreamResponse
    }
}

impl Response for UnblockDownstreamResponse {
    type Output = UnblockDownstreamOutput;

    fn deserialize(
        &mut self,
        frame: crate::instruction::RxFrame,
    ) -> Result<Self::Output, ResponseError> {
        check_response_error(&frame)?;
        let (flags, _) = DownstreamFlagsResponse::ref_from_prefix(&frame.payload)
            .map_err(|_| ResponseError::InvalidResponse)?;
        Ok(UnblockDownstreamOutput {
            downstream_link: flags.downstream_link(),
        })
    }
}
