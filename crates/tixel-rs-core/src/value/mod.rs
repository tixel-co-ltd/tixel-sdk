mod control_point;
mod pattern_intensity;
mod pulse_width;

pub use control_point::{ControlPoint, ControlPoints};
pub use pattern_intensity::PatternIntensity;
pub use pulse_width::{PULSE_WIDTH_PERIOD, PulseWidth, PulseWidthError};
pub use tixel_protocol::value::{
    Intensity, LoopBehavior, ModulationBank, PatternBank, Phase, SamplingConfig,
    SamplingConfigError, TransitionMode,
};
