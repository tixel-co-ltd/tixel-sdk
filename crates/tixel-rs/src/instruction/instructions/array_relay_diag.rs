use alloc::vec::Vec;
use bytes::BytesMut;
use tixel_protocol::{
    DeviceBlock, LaneMap, NUM_DEVICES_PER_LANE, RELAY_ERROR_SLOTS, ReadRelayDiagResponse,
    RelayDirection, RelayErrorKind,
};
use zerocopy::FromBytes;

use crate::{
    instruction::HalError,
    instruction::RxFrame,
    instruction::{Instruction, Response, Tag},
};
use tixel_rs_core::protocol::ErrorKind;

#[derive(Debug, Clone, Copy)]
pub struct ArrayRelayDiag {
    pub status: Option<ErrorKind>,
    pub counts: [u16; RELAY_ERROR_SLOTS],
    pub first: Option<(RelayDirection, RelayErrorKind)>,
    pub last: Option<(RelayDirection, RelayErrorKind)>,
    pub first_uptime_us: u32,
    pub last_uptime_us: u32,
    pub first_boot_seq: u16,
    pub last_boot_seq: u16,
}

impl From<&DeviceBlock<ReadRelayDiagResponse>> for ArrayRelayDiag {
    fn from(block: &DeviceBlock<ReadRelayDiagResponse>) -> Self {
        let wire = &block.body;
        Self {
            status: block.status(),
            counts: core::array::from_fn(|i| wire.counts[i].get()),
            first: wire.first(),
            last: wire.last(),
            first_uptime_us: wire.first_uptime_us.get(),
            last_uptime_us: wire.last_uptime_us.get(),
            first_boot_seq: wire.first_boot_seq.get(),
            last_boot_seq: wire.last_boot_seq.get(),
        }
    }
}

impl ArrayRelayDiag {
    pub fn is_present(&self) -> bool {
        self.status.is_some()
    }

    pub fn is_ok(&self) -> bool {
        self.status == Some(ErrorKind::NoError)
    }

    pub fn total(&self) -> u32 {
        self.counts.iter().map(|&c| u32::from(c)).sum()
    }

    pub fn count(&self, direction: RelayDirection, kind: RelayErrorKind) -> u16 {
        match (direction.code(), kind.code()) {
            (Some(direction), Some(kind)) => {
                self.counts[tixel_protocol::relay_code(direction, kind) as usize]
            }
            _ => 0,
        }
    }

    pub fn has_error(&self) -> bool {
        self.last.is_some()
    }
}

impl core::fmt::Display for ArrayRelayDiag {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self.status {
            None => return write!(f, "no response"),
            Some(ErrorKind::NoError) => {}
            Some(status) => return write!(f, "{status:?}"),
        }
        let Some((direction, kind)) = self.last else {
            return write!(f, "no relay error");
        };
        write!(f, "total={}", self.total())?;
        for (direction, kind) in RELAY_DIRECTIONS_AND_KINDS {
            let count = self.count(direction, kind);
            if count != 0 {
                write!(f, " {direction:?}/{kind:?}={count}")?;
            }
        }
        write!(
            f,
            " last={direction:?}/{kind:?}@{}us boot={}",
            self.last_uptime_us, self.last_boot_seq
        )?;
        if let Some((direction, kind)) = self.first {
            write!(
                f,
                " first={direction:?}/{kind:?}@{}us boot={}",
                self.first_uptime_us, self.first_boot_seq
            )?;
        }
        Ok(())
    }
}

const RELAY_DIRECTIONS_AND_KINDS: [(RelayDirection, RelayErrorKind); RELAY_ERROR_SLOTS] = [
    (RelayDirection::Upstream, RelayErrorKind::Read),
    (RelayDirection::Upstream, RelayErrorKind::Write),
    (RelayDirection::Upstream, RelayErrorKind::Oversized),
    (RelayDirection::Upstream, RelayErrorKind::Runt),
    (RelayDirection::Downstream, RelayErrorKind::Read),
    (RelayDirection::Downstream, RelayErrorKind::Write),
    (RelayDirection::Downstream, RelayErrorKind::Oversized),
    (RelayDirection::Downstream, RelayErrorKind::Runt),
];

#[derive(Debug, Clone)]
pub struct LaneRelayDiag {
    pub status: ErrorKind,
    pub devices: [ArrayRelayDiag; NUM_DEVICES_PER_LANE],
}

pub struct ArrayReadRelayDiag;

pub struct ArrayReadRelayDiagResponse;

impl Instruction for ArrayReadRelayDiag {
    type Response = ArrayReadRelayDiagResponse;

    fn tag() -> Tag {
        Tag::ArrayReadRelayDiag
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        ArrayReadRelayDiagResponse
    }
}

impl Response for ArrayReadRelayDiagResponse {
    type Output = Vec<LaneRelayDiag>;

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        let (lanes, _) =
            <LaneMap<DeviceBlock<ReadRelayDiagResponse>>>::ref_from_prefix(&frame.payload)
                .map_err(|_| HalError::InvalidResponse)?;
        Ok(lanes
            .iter()
            .map(|lane| LaneRelayDiag {
                status: lane.status(),
                devices: core::array::from_fn(|dev| ArrayRelayDiag::from(&lane.devices[dev])),
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use tixel_protocol::{
        RELAY_DIRECTION_DOWNSTREAM, RELAY_DIRECTION_UPSTREAM, RELAY_KIND_READ, RELAY_KIND_RUNT,
        relay_code,
    };

    use super::*;

    fn diag(status: u8, body: ReadRelayDiagResponse) -> ArrayRelayDiag {
        ArrayRelayDiag::from(&DeviceBlock { status, body })
    }

    #[test]
    fn a_status_of_zero_means_the_device_did_not_answer() {
        let absent = diag(0, ReadRelayDiagResponse::zeroed());
        assert_eq!(absent.status, None);
        assert!(!absent.is_present());
        assert!(!absent.is_ok());
    }

    #[test]
    fn a_device_that_answered_with_an_error_is_present_but_not_ok() {
        let failed = diag(
            u8::from(ErrorKind::UartTimeout),
            ReadRelayDiagResponse::zeroed(),
        );
        assert_eq!(failed.status, Some(ErrorKind::UartTimeout));
        assert!(failed.is_present());
        assert!(!failed.is_ok());
    }

    #[test]
    fn a_clean_device_reports_no_relay_error() {
        let clean = diag(
            u8::from(ErrorKind::NoError),
            ReadRelayDiagResponse::zeroed(),
        );
        assert!(clean.is_ok());
        assert!(!clean.has_error());
        assert_eq!(clean.total(), 0);
    }

    #[test]
    fn the_counts_are_read_back_per_direction_and_kind() {
        let mut body = ReadRelayDiagResponse::zeroed();
        body.counts[relay_code(RELAY_DIRECTION_UPSTREAM, RELAY_KIND_READ) as usize] = 4.into();
        body.counts[relay_code(RELAY_DIRECTION_DOWNSTREAM, RELAY_KIND_RUNT) as usize] = 1.into();
        body.first_code = relay_code(RELAY_DIRECTION_UPSTREAM, RELAY_KIND_READ);
        body.last_code = relay_code(RELAY_DIRECTION_DOWNSTREAM, RELAY_KIND_RUNT);

        let seen = diag(u8::from(ErrorKind::NoError), body);
        assert!(seen.has_error());
        assert_eq!(seen.total(), 5);
        assert_eq!(
            seen.count(RelayDirection::Upstream, RelayErrorKind::Read),
            4
        );
        assert_eq!(
            seen.count(RelayDirection::Downstream, RelayErrorKind::Runt),
            1
        );
        assert_eq!(
            seen.first,
            Some((RelayDirection::Upstream, RelayErrorKind::Read))
        );
        assert_eq!(
            seen.last,
            Some((RelayDirection::Downstream, RelayErrorKind::Runt))
        );
    }
}
