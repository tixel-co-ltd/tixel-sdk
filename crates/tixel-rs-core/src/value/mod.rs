mod control_point;
mod pattern_intensity;
mod pulse_width;
mod sampling_config;

pub use control_point::{ControlPoint, ControlPoints};
pub use pattern_intensity::PatternIntensity;
pub use pulse_width::{PULSE_WIDTH_PERIOD, PulseWidth, PulseWidthError};
pub use sampling_config::{SamplingConfig, SamplingConfigError};
pub use tixel_firmware_protocol::value::{Bank, Intensity, LoopBehavior, Phase, TransitionMode};
