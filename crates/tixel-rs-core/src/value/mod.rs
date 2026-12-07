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

use crate::common::Angle;

impl From<Angle> for Phase {
    #[inline]
    fn from(v: Angle) -> Self {
        Self::from_rad(v.rad())
    }
}

#[cfg(test)]
mod tests {
    use core::f32::consts::{FRAC_PI_2, PI};

    use super::*;
    use crate::common::units::rad;

    #[test]
    fn phase_from_angle() {
        assert_eq!(Phase(0x00), Phase::from(0.0 * rad));
        assert_eq!(Phase(0x80), Phase::from(PI * rad));
        assert_eq!(Phase(0x40), Phase::from(FRAC_PI_2 * rad));
        assert_eq!(Phase(0xC0), Phase::from(-FRAC_PI_2 * rad));
        assert_eq!(Phase(0x00), Phase::from(2.0 * PI * rad));
        assert_eq!(Phase(0xFF), Phase::from(-2.0 * PI / 256.0 * rad));
    }

    #[test]
    fn phase_from_complex() {
        assert_eq!(
            Phase(0x40),
            Phase::from(nalgebra::Complex::new(0.0f32, 1.0))
        );
        assert_eq!(
            Phase(0x80),
            Phase::from(nalgebra::Complex::new(-1.0f32, 0.0))
        );
    }
}
