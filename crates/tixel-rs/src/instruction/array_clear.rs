use bytes::BytesMut;
use tixel_protocol::{
    CLEAR_DIAG_ALL, CLEAR_DIAG_FAULT, CLEAR_DIAG_RELAY, CLEAR_DIAG_SYNC, ClearDiagRequest,
};
use zerocopy::IntoBytes;

use crate::instruction::{Ack, Instruction, Tag};

pub struct ArrayClear;

impl Instruction for ArrayClear {
    type Response = Ack;

    fn tag() -> Tag {
        Tag::ArrayClear
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        Ack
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

impl Instruction for ArrayClearDiag {
    type Response = Ack;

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
        Ack
    }
}
