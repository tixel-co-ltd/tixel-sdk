#![allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]

use thiserror::Error;
use tixel_protocol::MAX_PULSE_WIDTH;

pub const PULSE_WIDTH_PERIOD: u16 = 256;

#[derive(Clone, Debug, PartialEq, Error)]
#[non_exhaustive]
pub enum PulseWidthError {
    #[error("pulse width ({0}) is out of range [0, {max}]", max = MAX_PULSE_WIDTH)]
    PulseWidthOutOfRange(u8),
    #[error(
        "duty ratio ({0}) is out of range [0, {max}/{n}]",
        max = MAX_PULSE_WIDTH,
        n = PULSE_WIDTH_PERIOD
    )]
    DutyRatioOutOfRange(f32),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Hash)]
pub struct PulseWidth(u8);

impl PulseWidth {
    pub const ZERO: Self = Self(0);
    pub const MAX: Self = Self(MAX_PULSE_WIDTH);

    pub const fn new(pulse_width: u8) -> Result<Self, PulseWidthError> {
        if pulse_width > MAX_PULSE_WIDTH {
            return Err(PulseWidthError::PulseWidthOutOfRange(pulse_width));
        }
        Ok(Self(pulse_width))
    }

    pub fn from_duty(duty: f32) -> Result<Self, PulseWidthError> {
        let pulse_width = nalgebra::ComplexField::round(duty * f32::from(PULSE_WIDTH_PERIOD));
        if !(0.0..=0.5).contains(&duty) || pulse_width > f32::from(MAX_PULSE_WIDTH) {
            return Err(PulseWidthError::DutyRatioOutOfRange(duty));
        }
        Ok(Self(pulse_width as u8))
    }

    #[must_use]
    pub const fn pulse_width(self) -> u8 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_range_ends_at_half_the_period() {
        assert_eq!(Ok(PulseWidth::MAX), PulseWidth::new(128));
        assert_eq!(
            Err(PulseWidthError::PulseWidthOutOfRange(129)),
            PulseWidth::new(129)
        );
    }

    #[test]
    fn a_duty_maps_onto_the_period() {
        assert_eq!(Ok(PulseWidth::ZERO), PulseWidth::from_duty(0.0));
        assert_eq!(Ok(PulseWidth(64)), PulseWidth::from_duty(0.25));
        assert_eq!(Ok(PulseWidth::MAX), PulseWidth::from_duty(0.5));
        for duty in [-0.1, 0.51, f32::NAN] {
            assert!(PulseWidth::from_duty(duty).is_err(), "{duty}");
        }
    }
}
