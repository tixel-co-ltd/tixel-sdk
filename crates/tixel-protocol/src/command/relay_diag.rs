use zerocopy::{
    FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned,
    little_endian::{U16, U32},
};

pub const RELAY_ERROR_KINDS: usize = 4;
pub const RELAY_DIRECTIONS: usize = 2;
pub const RELAY_ERROR_SLOTS: usize = RELAY_ERROR_KINDS * RELAY_DIRECTIONS;

pub const RELAY_KIND_READ: u8 = 0;
pub const RELAY_KIND_WRITE: u8 = 1;
pub const RELAY_KIND_OVERSIZED: u8 = 2;
pub const RELAY_KIND_RUNT: u8 = 3;

pub const RELAY_DIRECTION_UPSTREAM: u8 = 0;
pub const RELAY_DIRECTION_DOWNSTREAM: u8 = 1;

pub const RELAY_CODE_NONE: u8 = 0xFF;

#[must_use]
pub const fn relay_code(direction: u8, kind: u8) -> u8 {
    direction * RELAY_ERROR_KINDS as u8 + kind
}

#[repr(C)]
#[derive(Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
pub struct ReadRelayDiagResponse {
    pub counts: [U16; RELAY_ERROR_SLOTS],
    pub first_uptime_us: U32,
    pub last_uptime_us: U32,
    pub first_boot_seq: U16,
    pub last_boot_seq: U16,
    pub first_code: u8,
    pub last_code: u8,
    pub reserved: [u8; 2],
}

impl ReadRelayDiagResponse {
    pub const fn zeroed() -> Self {
        Self {
            counts: [U16::ZERO; RELAY_ERROR_SLOTS],
            first_uptime_us: U32::ZERO,
            last_uptime_us: U32::ZERO,
            first_boot_seq: U16::ZERO,
            last_boot_seq: U16::ZERO,
            first_code: RELAY_CODE_NONE,
            last_code: RELAY_CODE_NONE,
            reserved: [0u8; 2],
        }
    }

    #[must_use]
    pub fn count(&self, direction: RelayDirection, kind: RelayErrorKind) -> u16 {
        match (direction.code(), kind.code()) {
            (Some(direction), Some(kind)) => {
                self.counts[relay_code(direction, kind) as usize].get()
            }
            _ => 0,
        }
    }

    #[must_use]
    pub fn first(&self) -> Option<(RelayDirection, RelayErrorKind)> {
        decode_relay_code(self.first_code)
    }

    #[must_use]
    pub fn last(&self) -> Option<(RelayDirection, RelayErrorKind)> {
        decode_relay_code(self.last_code)
    }
}

const _: () = assert!(core::mem::size_of::<ReadRelayDiagResponse>() == 32);

#[must_use]
pub fn decode_relay_code(code: u8) -> Option<(RelayDirection, RelayErrorKind)> {
    if code == RELAY_CODE_NONE {
        return None;
    }
    let direction = code / RELAY_ERROR_KINDS as u8;
    let kind = code % RELAY_ERROR_KINDS as u8;
    Some((RelayDirection::from(direction), RelayErrorKind::from(kind)))
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(any(feature = "impl-debug", test), derive(Debug))]
pub enum RelayDirection {
    Upstream,
    Downstream,
    Unknown(u8),
}

impl RelayDirection {
    #[must_use]
    pub const fn code(self) -> Option<u8> {
        match self {
            Self::Upstream => Some(RELAY_DIRECTION_UPSTREAM),
            Self::Downstream => Some(RELAY_DIRECTION_DOWNSTREAM),
            Self::Unknown(_) => None,
        }
    }
}

impl From<u8> for RelayDirection {
    fn from(v: u8) -> Self {
        match v {
            RELAY_DIRECTION_UPSTREAM => Self::Upstream,
            RELAY_DIRECTION_DOWNSTREAM => Self::Downstream,
            other => Self::Unknown(other),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(any(feature = "impl-debug", test), derive(Debug))]
pub enum RelayErrorKind {
    Read,
    Write,
    Oversized,
    Runt,
    Unknown(u8),
}

impl RelayErrorKind {
    #[must_use]
    pub const fn code(self) -> Option<u8> {
        match self {
            Self::Read => Some(RELAY_KIND_READ),
            Self::Write => Some(RELAY_KIND_WRITE),
            Self::Oversized => Some(RELAY_KIND_OVERSIZED),
            Self::Runt => Some(RELAY_KIND_RUNT),
            Self::Unknown(_) => None,
        }
    }
}

impl From<u8> for RelayErrorKind {
    fn from(v: u8) -> Self {
        match v {
            RELAY_KIND_READ => Self::Read,
            RELAY_KIND_WRITE => Self::Write,
            RELAY_KIND_OVERSIZED => Self::Oversized,
            RELAY_KIND_RUNT => Self::Runt,
            other => Self::Unknown(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_direction_and_kind_pair_has_its_own_slot() {
        let mut seen = [false; RELAY_ERROR_SLOTS];
        for direction in [RELAY_DIRECTION_UPSTREAM, RELAY_DIRECTION_DOWNSTREAM] {
            for kind in 0..RELAY_ERROR_KINDS as u8 {
                let slot = relay_code(direction, kind) as usize;
                assert!(!seen[slot]);
                seen[slot] = true;
            }
        }
        assert!(seen.iter().all(|&s| s));
    }

    #[test]
    fn a_code_round_trips_through_its_direction_and_kind() {
        let code = relay_code(RELAY_DIRECTION_DOWNSTREAM, RELAY_KIND_OVERSIZED);
        assert_eq!(
            decode_relay_code(code),
            Some((RelayDirection::Downstream, RelayErrorKind::Oversized))
        );
    }

    #[test]
    fn the_none_code_decodes_to_nothing() {
        assert_eq!(decode_relay_code(RELAY_CODE_NONE), None);
    }

    #[test]
    fn a_code_past_the_known_directions_keeps_its_raw_value() {
        assert_eq!(
            decode_relay_code(relay_code(2, RELAY_KIND_READ)),
            Some((RelayDirection::Unknown(2), RelayErrorKind::Read))
        );
    }

    #[test]
    fn a_zeroed_record_reports_no_error() {
        let response = ReadRelayDiagResponse::zeroed();
        assert_eq!(response.first(), None);
        assert_eq!(response.last(), None);
    }

    #[test]
    fn counts_are_read_back_per_direction_and_kind() {
        let mut response = ReadRelayDiagResponse::zeroed();
        response.counts[relay_code(RELAY_DIRECTION_UPSTREAM, RELAY_KIND_READ) as usize] = 3.into();
        response.counts[relay_code(RELAY_DIRECTION_DOWNSTREAM, RELAY_KIND_RUNT) as usize] =
            5.into();

        assert_eq!(
            response.count(RelayDirection::Upstream, RelayErrorKind::Read),
            3
        );
        assert_eq!(
            response.count(RelayDirection::Downstream, RelayErrorKind::Runt),
            5
        );
        assert_eq!(
            response.count(RelayDirection::Downstream, RelayErrorKind::Read),
            0
        );
    }

    #[test]
    fn an_unknown_direction_or_kind_counts_as_zero() {
        let mut response = ReadRelayDiagResponse::zeroed();
        response.counts[0] = 7.into();

        assert_eq!(
            response.count(RelayDirection::Unknown(9), RelayErrorKind::Read),
            0
        );
        assert_eq!(
            response.count(RelayDirection::Upstream, RelayErrorKind::Unknown(9)),
            0
        );
    }
}
