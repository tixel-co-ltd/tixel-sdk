pub use tixel_protocol::params::ULTRASOUND_FREQ_HZ;

pub const MOD_BUFFER_SAMPLES: usize = tixel_protocol::MOD_BUF_SIZE;

pub const BUFFER_SIZE_MIN: usize = 1;

pub const EMISSION_MAX_INDICES: usize = tixel_protocol::PATTERN_MAX_SAMPLES as usize;

pub const NUM_FOCI_MAX: u8 = tixel_protocol::MAX_FOCI;

pub use tixel_protocol::{
    PWE_TABLE_SIZE, SILENCER_DEFAULT_COMPLETION_STEPS_INTENSITY,
    SILENCER_DEFAULT_COMPLETION_STEPS_PHASE,
};
