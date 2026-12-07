use bytes::BytesMut;
use tixel_protocol::ReadLastFaultResponse;
use zerocopy::FromBytes;

use crate::{
    instruction::HalError,
    instruction::RxFrame,
    instruction::{FaultInfo, Instruction, Response, Tag, check_response_error},
};

pub struct GatewayReadLastFault;

pub struct GatewayReadLastFaultResponse;

impl Instruction for GatewayReadLastFault {
    type Response = GatewayReadLastFaultResponse;

    fn tag() -> Tag {
        Tag::GatewayReadLastFault
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        GatewayReadLastFaultResponse
    }
}

impl Response for GatewayReadLastFaultResponse {
    type Output = FaultInfo;

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        check_response_error(&frame)?;
        let (wire, _) = ReadLastFaultResponse::ref_from_prefix(&frame.payload)
            .map_err(|_| HalError::InvalidResponse)?;
        Ok(FaultInfo::from(wire))
    }
}
