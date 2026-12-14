use alloc::vec::Vec;
use bytes::Bytes;
use tixel_protocol::{ARRAY_ECHO_DATA_MAX, ARRAY_ECHO_HEADER_LEN, ARRAY_ECHO_SLOTS};

use crate::{
    instruction::HalError,
    instruction::RxFrame,
    instruction::{Instruction, Response, Tag, check_response_error},
};

pub struct ArrayEcho {
    data: Bytes,
}

pub struct ArrayEchoResponse {
    data_len: usize,
}

impl ArrayEcho {
    pub fn new(data: Bytes) -> Self {
        Self { data }
    }
}

impl Instruction for ArrayEcho {
    type Response = ArrayEchoResponse;

    fn tag() -> Tag {
        Tag::ArrayEcho
    }

    fn serialize(&self, buf: &mut bytes::BytesMut) {
        buf.extend_from_slice(&self.data);
    }

    fn create_response(&self) -> Self::Response {
        ArrayEchoResponse {
            data_len: self.data.len().min(ARRAY_ECHO_DATA_MAX),
        }
    }
}

impl Response for ArrayEchoResponse {
    type Output = Vec<Bytes>;

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        check_response_error(&frame)?;
        let slot_len = ARRAY_ECHO_HEADER_LEN + self.data_len;
        if frame.payload.len() < ARRAY_ECHO_SLOTS * slot_len {
            return Err(HalError::InvalidResponse);
        }
        Ok((0..ARRAY_ECHO_SLOTS)
            .map(|i| {
                frame
                    .payload
                    .slice(i * slot_len + ARRAY_ECHO_HEADER_LEN..(i + 1) * slot_len)
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::BytesMut;
    use core::net::Ipv6Addr;
    use tixel_protocol::ARRAY_ECHO_SLOT_MAX;
    use tixel_rs_core::protocol::{ErrorKind, TixelHeader};

    fn echoed_frame(instruction: &ArrayEcho, error: ErrorKind) -> RxFrame {
        let mut response = BytesMut::new();
        response.extend_from_slice(&[u8::from(ErrorKind::NoError)]);
        instruction.serialize(&mut response);
        let slot = response.len().min(ARRAY_ECHO_SLOT_MAX);
        let mut payload = BytesMut::new();
        for _ in 0..ARRAY_ECHO_SLOTS {
            payload.extend_from_slice(&response[..slot]);
        }
        let mut header = TixelHeader::new(0, Tag::ArrayEcho);
        header.set_error(error);
        RxFrame {
            src_addr: Ipv6Addr::UNSPECIFIED,
            header,
            payload: payload.freeze(),
        }
    }

    #[test]
    fn all_zero_data_round_trips() {
        let data = Bytes::from_static(&[0u8; 8]);
        let instruction = ArrayEcho::new(data.clone());
        let frame = echoed_frame(&instruction, ErrorKind::NoError);

        let slots = instruction
            .create_response()
            .deserialize(frame)
            .expect("all-zero echo data must round trip");

        assert_eq!(slots.len(), ARRAY_ECHO_SLOTS);
        assert!(slots.iter().all(|slot| slot == &data));
    }

    #[test]
    fn serialize_carries_the_user_data_verbatim() {
        let mut buf = BytesMut::new();
        ArrayEcho::new(Bytes::from_static(&[0xAA, 0xBB])).serialize(&mut buf);

        assert_eq!(&buf[..], &[0xAA, 0xBB]);
    }

    #[test]
    fn data_longer_than_the_slot_is_truncated_consistently() {
        let data = Bytes::from(vec![0x5A; ARRAY_ECHO_DATA_MAX + 10]);
        let instruction = ArrayEcho::new(data);
        let frame = echoed_frame(&instruction, ErrorKind::NoError);

        let slots = instruction
            .create_response()
            .deserialize(frame)
            .expect("oversized echo data must still deserialize");

        assert!(slots.iter().all(|slot| slot.len() == ARRAY_ECHO_DATA_MAX));
    }

    #[test]
    fn remote_error_is_reported_instead_of_invalid_response() {
        let instruction = ArrayEcho::new(Bytes::from_static(&[0u8; 8]));
        let mut header = TixelHeader::new(0, Tag::ArrayEcho);
        header.set_error(ErrorKind::Unknown);
        let frame = RxFrame {
            src_addr: Ipv6Addr::UNSPECIFIED,
            header,
            payload: Bytes::new(),
        };

        assert!(matches!(
            instruction.create_response().deserialize(frame),
            Err(HalError::RemoteError(ErrorKind::Unknown))
        ));
    }
}
