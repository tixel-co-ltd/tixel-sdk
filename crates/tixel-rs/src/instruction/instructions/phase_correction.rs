use alloc::vec::Vec;
use bytes::{Bytes, BytesMut};
use tixel_protocol::{
    DeviceBlock, LaneMap, NUM_DEVICES_PER_LANE, PHASE_CORRECTION_DEVICE_SIZE,
    ReadPhaseCorrectionResponse,
};
use zerocopy::FromBytes;

use crate::{
    instruction::HalError,
    instruction::RxFrame,
    instruction::{Instruction, Response, Tag, check_response_error},
};
use tixel_rs_core::protocol::ErrorKind;

pub struct ArrayWritePhaseCorrection {
    pub data: Bytes,
}

pub struct ArrayWritePhaseCorrectionResponse;

impl Instruction for ArrayWritePhaseCorrection {
    type Response = ArrayWritePhaseCorrectionResponse;

    fn tag() -> Tag {
        Tag::ArrayWritePhaseCorrection
    }

    fn serialize(&self, buf: &mut BytesMut) {
        buf.extend_from_slice(&self.data);
    }

    fn create_response(&self) -> Self::Response {
        ArrayWritePhaseCorrectionResponse
    }
}

impl Response for ArrayWritePhaseCorrectionResponse {
    type Output = ();

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        check_response_error(&frame)
    }
}

pub struct ArrayStorePhaseCorrection;

pub struct ArrayStorePhaseCorrectionResponse;

impl Instruction for ArrayStorePhaseCorrection {
    type Response = ArrayStorePhaseCorrectionResponse;

    fn tag() -> Tag {
        Tag::ArrayStorePhaseCorrection
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        ArrayStorePhaseCorrectionResponse
    }
}

impl Response for ArrayStorePhaseCorrectionResponse {
    type Output = ();

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        check_response_error(&frame)
    }
}

pub struct ArrayRestorePhaseCorrection;

pub struct ArrayRestorePhaseCorrectionResponse;

impl Instruction for ArrayRestorePhaseCorrection {
    type Response = ArrayRestorePhaseCorrectionResponse;

    fn tag() -> Tag {
        Tag::ArrayRestorePhaseCorrection
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        ArrayRestorePhaseCorrectionResponse
    }
}

impl Response for ArrayRestorePhaseCorrectionResponse {
    type Output = ();

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        check_response_error(&frame)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ArrayPhaseCorrection {
    pub status: Option<ErrorKind>,
    pub phases: [u8; PHASE_CORRECTION_DEVICE_SIZE],
}

impl From<&DeviceBlock<ReadPhaseCorrectionResponse>> for ArrayPhaseCorrection {
    fn from(block: &DeviceBlock<ReadPhaseCorrectionResponse>) -> Self {
        Self {
            status: block.status(),
            phases: block.body.phases,
        }
    }
}

impl ArrayPhaseCorrection {
    pub fn is_present(&self) -> bool {
        self.status.is_some()
    }

    pub fn is_ok(&self) -> bool {
        self.status == Some(ErrorKind::NoError)
    }
}

#[derive(Debug, Clone)]
pub struct LanePhaseCorrection {
    pub status: ErrorKind,
    pub devices: [ArrayPhaseCorrection; NUM_DEVICES_PER_LANE],
}

pub struct ArrayReadPhaseCorrection;

pub struct ArrayReadPhaseCorrectionResponse;

impl Instruction for ArrayReadPhaseCorrection {
    type Response = ArrayReadPhaseCorrectionResponse;

    fn tag() -> Tag {
        Tag::ArrayReadPhaseCorrection
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        ArrayReadPhaseCorrectionResponse
    }
}

impl Response for ArrayReadPhaseCorrectionResponse {
    type Output = Vec<LanePhaseCorrection>;

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        let (lanes, _) =
            <LaneMap<DeviceBlock<ReadPhaseCorrectionResponse>>>::ref_from_prefix(&frame.payload)
                .map_err(|_| HalError::InvalidResponse)?;
        Ok(lanes
            .iter()
            .map(|lane| LanePhaseCorrection {
                status: lane.status(),
                devices: core::array::from_fn(|dev| ArrayPhaseCorrection::from(&lane.devices[dev])),
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(status: u8, fill: u8) -> DeviceBlock<ReadPhaseCorrectionResponse> {
        DeviceBlock {
            status,
            body: ReadPhaseCorrectionResponse {
                phases: [fill; PHASE_CORRECTION_DEVICE_SIZE],
            },
        }
    }

    #[test]
    fn a_status_of_zero_means_the_device_did_not_answer() {
        let absent = ArrayPhaseCorrection::from(&block(0, 0));
        assert_eq!(absent.status, None);
        assert!(!absent.is_present());
        assert!(!absent.is_ok());
    }

    #[test]
    fn a_device_that_answered_carries_its_table() {
        let present = ArrayPhaseCorrection::from(&block(u8::from(ErrorKind::NoError), 0x7F));
        assert!(present.is_ok());
        assert_eq!(present.phases, [0x7F; PHASE_CORRECTION_DEVICE_SIZE]);
    }
}
