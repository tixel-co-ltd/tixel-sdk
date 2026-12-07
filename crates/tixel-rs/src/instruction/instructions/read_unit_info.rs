use core::net::Ipv6Addr;

use tixel_protocol::UnitInfoResponse;
use zerocopy::FromBytes;

use crate::{
    instruction::HalError,
    instruction::{Instruction, Response, Tag, check_response_error},
};

pub struct ReadUnitInfo;

pub struct ReadUnitInfoResponse;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadUnitInfoOutput {
    pub unit_id: u8,
    pub addr: Ipv6Addr,
    pub downstream_link: bool,
    pub downstream_blocked: bool,
    pub failsafe: bool,
    pub mac_salt: u32,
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
    ) -> Result<Self::Output, HalError> {
        check_response_error(&frame)?;
        let (info, _) = UnitInfoResponse::ref_from_prefix(&frame.payload)
            .map_err(|_| HalError::InvalidResponse)?;
        Ok(ReadUnitInfoOutput {
            unit_id: info.unit_id,
            addr: frame.src_addr,
            downstream_link: info.downstream_link(),
            downstream_blocked: info.downstream_blocked(),
            failsafe: info.failsafe(),
            mac_salt: info.mac_salt.get(),
        })
    }
}
