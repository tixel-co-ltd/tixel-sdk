use bytes::BytesMut;
use tixel_protocol::{
    CLEAR_DIAG_ALL, CLEAR_DIAG_FAULT, CLEAR_DIAG_RELAY, CLEAR_DIAG_SYNC, ClearDiagRequest,
};
use zerocopy::IntoBytes;

use crate::{
    instruction::HalError,
    instruction::RxFrame,
    instruction::{Instruction, Response, Tag, check_response_error},
};

pub struct ArrayClear;

pub struct ArrayClearResponse;

impl Instruction for ArrayClear {
    type Response = ArrayClearResponse;

    fn tag() -> Tag {
        Tag::ArrayClear
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        ArrayClearResponse
    }
}

impl Response for ArrayClearResponse {
    type Output = ();

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        check_response_error(&frame)
    }
}

pub struct ArrayClearDiag {
    pub targets: u8,
}

impl ArrayClearDiag {
    #[must_use]
    pub const fn all() -> Self {
        Self {
            targets: CLEAR_DIAG_ALL,
        }
    }

    #[must_use]
    pub const fn sync() -> Self {
        Self {
            targets: CLEAR_DIAG_SYNC,
        }
    }

    #[must_use]
    pub const fn relay() -> Self {
        Self {
            targets: CLEAR_DIAG_RELAY,
        }
    }

    #[must_use]
    pub const fn fault() -> Self {
        Self {
            targets: CLEAR_DIAG_FAULT,
        }
    }
}

pub struct ArrayClearDiagResponse;

impl Instruction for ArrayClearDiag {
    type Response = ArrayClearDiagResponse;

    fn tag() -> Tag {
        Tag::ArrayClearDiag
    }

    fn serialize(&self, buf: &mut BytesMut) {
        buf.extend_from_slice(
            ClearDiagRequest {
                targets: self.targets,
            }
            .as_bytes(),
        );
    }

    fn create_response(&self) -> Self::Response {
        ArrayClearDiagResponse
    }
}

impl Response for ArrayClearDiagResponse {
    type Output = ();

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        check_response_error(&frame)
    }
}
