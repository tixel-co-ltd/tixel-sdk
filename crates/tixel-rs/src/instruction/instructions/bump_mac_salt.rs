use tixel_protocol::BumpMacSaltRequest;
use zerocopy::IntoBytes;

use crate::instruction::{Instruction, Response, Tag, check_response_error};

/// Moves one Unit to a fresh MAC address by bumping the salt it hashes into its own, then
/// resetting it. Only the Unit whose `unit_id` matches answers, so send it with
/// `Driver::send_to` rather than a broadcast `send`.
pub struct BumpMacSalt {
    pub unit_id: u8,
}

pub struct BumpMacSaltResponse;

impl Instruction for BumpMacSalt {
    type Response = BumpMacSaltResponse;

    fn tag() -> Tag {
        Tag::GatewayBumpMacSalt
    }

    fn serialize(&self, buf: &mut bytes::BytesMut) {
        buf.extend_from_slice(
            BumpMacSaltRequest {
                unit_id: self.unit_id,
            }
            .as_bytes(),
        );
    }

    fn create_response(&self) -> Self::Response {
        BumpMacSaltResponse
    }
}

impl Response for BumpMacSaltResponse {
    type Output = ();

    fn deserialize(
        &mut self,
        frame: crate::instruction::RxFrame,
    ) -> Result<Self::Output, crate::instruction::HalError> {
        check_response_error(&frame)
    }
}
