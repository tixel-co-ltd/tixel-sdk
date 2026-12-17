use bytes::{Bytes, BytesMut};
use tixel_protocol::{
    ChangePatternBankRequest, ConfigFociPatternRequest, ConfigFociTransducersRequest,
    ConfigPatternRequest, LoopBehavior, PatternBank, WritePatternComponentRequest,
    WritePatternFociRequest,
};
use zerocopy::IntoBytes;

use crate::{
    instruction::ResponseError,
    instruction::RxFrame,
    instruction::{Instruction, Response, Tag, check_response_error},
};

pub struct ArrayWritePatternPhase {
    pub bank: PatternBank,
    pub index: u16,
    pub data: Bytes,
}

pub struct ArrayWritePatternIntensity {
    pub bank: PatternBank,
    pub index: u16,
    pub data: Bytes,
}

pub struct ArrayWritePatternPacked {
    pub bank: PatternBank,
    pub index: u16,
    pub data: Bytes,
}

pub struct ArrayConfigPattern {
    pub bank: PatternBank,
    pub divider: u16,
    pub size: u16,
    pub loop_behavior: LoopBehavior,
}

pub struct ArrayChangePatternBank {
    pub bank: PatternBank,
    pub transition_mode: u8,
}

pub struct ArrayPatternResponse;

impl Response for ArrayPatternResponse {
    type Output = ();

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, ResponseError> {
        check_response_error(&frame)
    }
}

fn serialize_component(bank: PatternBank, index: u16, data: &Bytes, buf: &mut BytesMut) {
    buf.extend_from_slice(
        WritePatternComponentRequest {
            bank,
            reserved: 0,
            index: index.into(),
        }
        .as_bytes(),
    );
    buf.extend_from_slice(data);
}

impl Instruction for ArrayWritePatternPhase {
    type Response = ArrayPatternResponse;

    fn tag() -> Tag {
        Tag::ArrayWritePatternPhase
    }

    fn serialize(&self, buf: &mut BytesMut) {
        serialize_component(self.bank, self.index, &self.data, buf);
    }

    fn create_response(&self) -> Self::Response {
        ArrayPatternResponse
    }
}

impl Instruction for ArrayWritePatternIntensity {
    type Response = ArrayPatternResponse;

    fn tag() -> Tag {
        Tag::ArrayWritePatternIntensity
    }

    fn serialize(&self, buf: &mut BytesMut) {
        serialize_component(self.bank, self.index, &self.data, buf);
    }

    fn create_response(&self) -> Self::Response {
        ArrayPatternResponse
    }
}

impl Instruction for ArrayWritePatternPacked {
    type Response = ArrayPatternResponse;

    fn tag() -> Tag {
        Tag::ArrayWritePatternPacked
    }

    fn serialize(&self, buf: &mut BytesMut) {
        serialize_component(self.bank, self.index, &self.data, buf);
    }

    fn create_response(&self) -> Self::Response {
        ArrayPatternResponse
    }
}

impl Instruction for ArrayConfigPattern {
    type Response = ArrayPatternResponse;

    fn tag() -> Tag {
        Tag::ArrayConfigPattern
    }

    fn serialize(&self, buf: &mut BytesMut) {
        buf.extend_from_slice(
            ConfigPatternRequest {
                bank: self.bank,
                reserved: 0,
                divider: self.divider.into(),
                size: self.size.into(),
                rep: self.loop_behavior.to_wire().into(),
            }
            .as_bytes(),
        );
    }

    fn create_response(&self) -> Self::Response {
        ArrayPatternResponse
    }
}

impl Instruction for ArrayChangePatternBank {
    type Response = ArrayPatternResponse;

    fn tag() -> Tag {
        Tag::ArrayChangePatternBank
    }

    fn serialize(&self, buf: &mut BytesMut) {
        buf.extend_from_slice(
            ChangePatternBankRequest {
                bank: self.bank,
                transition_mode: self.transition_mode,
            }
            .as_bytes(),
        );
    }

    fn create_response(&self) -> Self::Response {
        ArrayPatternResponse
    }
}

pub struct ArrayConfigFociPattern {
    pub num_foci: u8,
    pub coord_shift: u8,
    pub sound_speed: u16,
}

pub struct ArrayConfigFociTransducers {
    pub block_id: u8,
    pub table: Bytes,
}

pub struct ArrayWritePatternFoci {
    pub bank: PatternBank,
    pub index: u16,
    pub count: u8,
    pub foci: Bytes,
}

impl Instruction for ArrayConfigFociPattern {
    type Response = ArrayPatternResponse;

    fn tag() -> Tag {
        Tag::ArrayConfigFociPattern
    }

    fn serialize(&self, buf: &mut BytesMut) {
        buf.extend_from_slice(
            ConfigFociPatternRequest {
                num_foci: self.num_foci,
                coord_shift: self.coord_shift,
                sound_speed: self.sound_speed.into(),
            }
            .as_bytes(),
        );
    }

    fn create_response(&self) -> Self::Response {
        ArrayPatternResponse
    }
}

impl Instruction for ArrayConfigFociTransducers {
    type Response = ArrayPatternResponse;

    fn tag() -> Tag {
        Tag::ArrayConfigFociTransducers
    }

    fn serialize(&self, buf: &mut BytesMut) {
        buf.extend_from_slice(
            ConfigFociTransducersRequest {
                block_id: self.block_id,
                reserved: 0,
            }
            .as_bytes(),
        );
        buf.extend_from_slice(&self.table);
    }

    fn create_response(&self) -> Self::Response {
        ArrayPatternResponse
    }
}

impl Instruction for ArrayWritePatternFoci {
    type Response = ArrayPatternResponse;

    fn tag() -> Tag {
        Tag::ArrayWritePatternFoci
    }

    fn serialize(&self, buf: &mut BytesMut) {
        buf.extend_from_slice(
            WritePatternFociRequest {
                bank: self.bank,
                count: self.count,
                index: self.index.into(),
            }
            .as_bytes(),
        );
        buf.extend_from_slice(&self.foci);
    }

    fn create_response(&self) -> Self::Response {
        ArrayPatternResponse
    }
}
