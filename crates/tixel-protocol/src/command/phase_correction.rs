use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned};

use crate::params::{LANES_PER_UNIT, TRANSDUCERS_PER_DEVICE};

use super::pattern::PATTERN_DATA_SIZE;

pub const PHASE_CORRECTION_NONE: u8 = 0;

pub const PHASE_CORRECTION_DEVICE_SIZE: usize = TRANSDUCERS_PER_DEVICE;

pub const PHASE_CORRECTION_LANE_SIZE: usize = PATTERN_DATA_SIZE;

pub const PHASE_CORRECTION_UNIT_SIZE: usize = LANES_PER_UNIT * PHASE_CORRECTION_LANE_SIZE;

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[cfg_attr(any(feature = "impl-debug", test), derive(Debug))]
pub struct ReadPhaseCorrectionResponse {
    pub phases: [u8; PHASE_CORRECTION_DEVICE_SIZE],
}

impl ReadPhaseCorrectionResponse {
    pub const fn zeroed() -> Self {
        Self {
            phases: [PHASE_CORRECTION_NONE; PHASE_CORRECTION_DEVICE_SIZE],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_unit_carries_one_correction_byte_per_transducer() {
        assert_eq!(PHASE_CORRECTION_DEVICE_SIZE, TRANSDUCERS_PER_DEVICE);
        assert_eq!(
            PHASE_CORRECTION_LANE_SIZE,
            crate::NUM_DEVICES_PER_LANE * PHASE_CORRECTION_DEVICE_SIZE
        );
        assert_eq!(
            PHASE_CORRECTION_UNIT_SIZE,
            LANES_PER_UNIT * PHASE_CORRECTION_LANE_SIZE
        );
    }

    #[test]
    fn the_response_is_the_bare_correction_table() {
        assert_eq!(
            size_of::<ReadPhaseCorrectionResponse>(),
            PHASE_CORRECTION_DEVICE_SIZE
        );
        assert_eq!(
            ReadPhaseCorrectionResponse::zeroed().phases,
            [0u8; PHASE_CORRECTION_DEVICE_SIZE]
        );
    }
}
