use bytes::BytesMut;
use tixel_protocol::{
    ConfigSilencerRequest, SILENCER_MODE_FIXED_COMPLETION_TIME, SILENCER_MODE_FIXED_UPDATE_RATE,
};
use zerocopy::IntoBytes;

use crate::{
    instruction::HalError,
    instruction::RxFrame,
    instruction::{Instruction, Response, Tag, check_response_error},
};

pub struct ArrayConfigSilencer {
    pub mode: u8,
    pub phase_value: u16,
    pub intensity_value: u16,
}

impl ArrayConfigSilencer {
    #[must_use]
    pub const fn fixed_update_rate(phase_value: u16, intensity_value: u16) -> Self {
        Self {
            mode: SILENCER_MODE_FIXED_UPDATE_RATE,
            phase_value,
            intensity_value,
        }
    }

    #[must_use]
    pub const fn fixed_completion_time(phase_value: u16, intensity_value: u16) -> Self {
        Self {
            mode: SILENCER_MODE_FIXED_COMPLETION_TIME,
            phase_value,
            intensity_value,
        }
    }
}

pub struct ArrayConfigSilencerResponse;

impl Instruction for ArrayConfigSilencer {
    type Response = ArrayConfigSilencerResponse;

    fn tag() -> Tag {
        Tag::ArrayConfigSilencer
    }

    fn serialize(&self, buf: &mut BytesMut) {
        buf.extend_from_slice(
            ConfigSilencerRequest {
                mode: self.mode,
                flags: 0,
                phase_value: self.phase_value.into(),
                intensity_value: self.intensity_value.into(),
            }
            .as_bytes(),
        );
    }

    fn create_response(&self) -> Self::Response {
        ArrayConfigSilencerResponse
    }
}

impl Response for ArrayConfigSilencerResponse {
    type Output = ();

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        check_response_error(&frame)
    }
}
