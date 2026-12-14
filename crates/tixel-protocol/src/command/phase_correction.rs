use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned};

use crate::params::{LANES_PER_UNIT, NUM_BLOCKS_PER_LANE, TRANSDUCERS_PER_BLOCK};

pub const PHASE_CORRECTION_NONE: u8 = 0;

pub const PHASE_CORRECTION_BLOCK_SIZE: usize = TRANSDUCERS_PER_BLOCK;

pub const PHASE_CORRECTION_LANE_SIZE: usize = NUM_BLOCKS_PER_LANE * PHASE_CORRECTION_BLOCK_SIZE;

pub const PHASE_CORRECTION_UNIT_SIZE: usize = LANES_PER_UNIT * PHASE_CORRECTION_LANE_SIZE;

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[cfg_attr(any(feature = "impl-debug", test), derive(Debug))]
pub struct ReadPhaseCorrectionResponse {
    pub phases: [u8; PHASE_CORRECTION_BLOCK_SIZE],
}

const _: () = assert!(size_of::<ReadPhaseCorrectionResponse>() == 14);

impl ReadPhaseCorrectionResponse {
    pub const fn zeroed() -> Self {
        Self {
            phases: [PHASE_CORRECTION_NONE; PHASE_CORRECTION_BLOCK_SIZE],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_response_is_the_bare_correction_table() {
        assert_eq!(
            ReadPhaseCorrectionResponse::zeroed().phases,
            [0u8; PHASE_CORRECTION_BLOCK_SIZE]
        );
    }
}
