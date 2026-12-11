use crate::params::{LANES_PER_UNIT, NUM_BLOCKS_PER_LANE};

/// The Gateway answers `ArrayEcho` with one fixed-size slot per block: a status byte followed by
/// whatever that block echoed back.
pub const ARRAY_ECHO_SLOT_MAX: usize = 64;
pub const ARRAY_ECHO_SLOTS: usize = LANES_PER_UNIT * NUM_BLOCKS_PER_LANE;
pub const ARRAY_ECHO_HEADER_LEN: usize = 1;
pub const ARRAY_ECHO_DATA_MAX: usize = ARRAY_ECHO_SLOT_MAX - ARRAY_ECHO_HEADER_LEN;
