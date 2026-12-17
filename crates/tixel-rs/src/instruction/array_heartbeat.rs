use bytes::BytesMut;
use std::vec::Vec;
use tixel_protocol::{LANES_PER_UNIT, LaneMap, NUM_BLOCKS_PER_LANE};
use zerocopy::FromBytes;

use crate::{
    instruction::ResponseError,
    instruction::RxFrame,
    instruction::{Instruction, Response, Tag},
};
use tixel_rs_core::protocol::ErrorKind;

#[derive(Debug, Clone)]
pub struct LaneHeartbeat {
    pub status: ErrorKind,
    pub blocks: [ErrorKind; NUM_BLOCKS_PER_LANE],
}

impl std::fmt::Display for LaneHeartbeat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.status.is_uart_error() {
            return write!(f, "{:?}", self.status);
        }
        let runs = run_length_encode(&self.blocks);
        if runs.len() == 1 {
            return write!(f, "{:?}", runs[0].2);
        }
        let mut first = true;
        for (start, end, kind) in runs {
            if !first {
                write!(f, ", ")?;
            }
            first = false;
            if start == end {
                write!(f, "{}: {:?}", start, kind)?;
            } else {
                write!(f, "{}-{}: {:?}", start, end, kind)?;
            }
        }
        Ok(())
    }
}

fn run_length_encode<T: PartialEq + Copy>(slice: &[T]) -> Vec<(usize, usize, T)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < slice.len() {
        let v = slice[i];
        let start = i;
        while i + 1 < slice.len() && slice[i + 1] == v {
            i += 1;
        }
        out.push((start, i, v));
        i += 1;
    }
    out
}

pub struct ArrayHeartbeat;

pub struct ArrayHeartbeatResponse;

impl Instruction for ArrayHeartbeat {
    type Response = ArrayHeartbeatResponse;

    fn tag() -> Tag {
        Tag::ArrayHeartbeat
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        ArrayHeartbeatResponse
    }
}

impl Response for ArrayHeartbeatResponse {
    type Output = Vec<LaneHeartbeat>;

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, ResponseError> {
        let (lanes, _) = <LaneMap<u8>>::ref_from_prefix(&frame.payload)
            .map_err(|_| ResponseError::InvalidResponse)?;
        Ok(lanes
            .iter()
            .map(|lane| LaneHeartbeat {
                status: lane.status(),
                blocks: lane.blocks.map(ErrorKind::from),
            })
            .collect())
    }
}

const _: () = assert!(LANES_PER_UNIT == 4);
