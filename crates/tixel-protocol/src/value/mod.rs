mod bank;
mod emission;
mod freq;
mod intensity;
mod loop_behavior;
mod phase;
mod sampling_config;
mod transition_mode;

pub use bank::{ModulationBank, PatternBank};
pub use emission::Emission;
pub use freq::{Freq, Hz, kHz};
pub use intensity::Intensity;
pub use loop_behavior::LoopBehavior;
pub use phase::Phase;
pub use sampling_config::{SamplingConfig, SamplingConfigError, ULTRASOUND_PERIOD};
pub use transition_mode::{
    TRANSITION_MODE_EXT, TRANSITION_MODE_IMMEDIATE, TRANSITION_MODE_SYNC_IDX, TransitionMode,
};
