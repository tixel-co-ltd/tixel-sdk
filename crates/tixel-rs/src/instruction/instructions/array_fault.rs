use alloc::vec::Vec;
use bytes::BytesMut;
use tixel_protocol::{LaneMap, NUM_BLOCKS_PER_LANE, ReadLastFaultResponse};
use zerocopy::FromBytes;

use crate::{
    instruction::HalError,
    instruction::RxFrame,
    instruction::{FaultInfo, Instruction, Response, Tag},
};
use tixel_rs_core::protocol::ErrorKind;

#[derive(Debug, Clone)]
pub struct LaneFaultInfo {
    pub status: ErrorKind,
    pub blocks: [FaultInfo; NUM_BLOCKS_PER_LANE],
}

pub struct ArrayReadLastFault;

pub struct ArrayReadLastFaultResponse;

impl Instruction for ArrayReadLastFault {
    type Response = ArrayReadLastFaultResponse;

    fn tag() -> Tag {
        Tag::ArrayReadLastFault
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        ArrayReadLastFaultResponse
    }
}

impl Response for ArrayReadLastFaultResponse {
    type Output = Vec<LaneFaultInfo>;

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        let (lanes, _) = <LaneMap<ReadLastFaultResponse>>::ref_from_prefix(&frame.payload)
            .map_err(|_| HalError::InvalidResponse)?;
        Ok(lanes
            .iter()
            .map(|lane| LaneFaultInfo {
                status: lane.status(),
                blocks: core::array::from_fn(|dev| FaultInfo::from(&lane.blocks[dev])),
            })
            .collect())
    }
}
