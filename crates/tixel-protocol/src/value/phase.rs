use core::f32::consts::PI;

use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned};

#[repr(transparent)]
#[derive(
    Clone, Copy, PartialEq, Eq, Default, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned,
)]
pub struct Phase(pub u8);

impl core::fmt::Debug for Phase {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "0x{:02X}", self.0)
    }
}

impl Phase {
    pub const ZERO: Self = Self(0);
    pub const PI: Self = Self(0x80);

    #[must_use]
    pub const fn rad(&self) -> f32 {
        self.0 as f32 / 256.0 * 2.0 * PI
    }
}

const LSB_PER_RAD: f32 = 256.0 / (2.0 * PI);
const LSB_LIMIT: f32 = 2_147_483_648.0;
const ROUND_TO_MULTIPLE_OF_512: f32 = 6_442_450_944.0;
const ROUND_TO_INTEGER: f32 = 12_582_912.0;

impl Phase {
    #[doc(hidden)]
    #[inline]
    #[must_use]
    pub fn from_rad(rad: f32) -> Self {
        #[allow(clippy::manual_clamp)]
        let lsb = (rad * LSB_PER_RAD).max(-LSB_LIMIT).min(LSB_LIMIT);
        let turns = (lsb + ROUND_TO_MULTIPLE_OF_512) - ROUND_TO_MULTIPLE_OF_512;
        let rounded = (lsb - turns) + ROUND_TO_INTEGER;
        #[allow(clippy::cast_possible_truncation)]
        Self(rounded.to_bits() as u8)
    }
}

#[cfg(feature = "complex")]
impl From<num_complex::Complex<f32>> for Phase {
    fn from(v: num_complex::Complex<f32>) -> Self {
        Self::from_rad(v.arg())
    }
}

impl core::ops::Add<Phase> for Phase {
    type Output = Phase;

    fn add(self, rhs: Phase) -> Self::Output {
        Phase(self.0.wrapping_add(rhs.0))
    }
}

impl core::ops::AddAssign for Phase {
    fn add_assign(&mut self, rhs: Phase) {
        self.0 = self.0.wrapping_add(rhs.0);
    }
}

impl core::ops::Sub<Phase> for Phase {
    type Output = Phase;

    fn sub(self, rhs: Phase) -> Self::Output {
        Phase(self.0.wrapping_sub(rhs.0))
    }
}

impl core::ops::SubAssign for Phase {
    fn sub_assign(&mut self, rhs: Phase) {
        self.0 = self.0.wrapping_sub(rhs.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_sub_wrap() {
        assert_eq!(Phase(0x7E), Phase(0x7F) + Phase(0xFF));
        assert_eq!(Phase(0x80), Phase(0x7F) - Phase(0xFF));
    }

    #[cfg(feature = "complex")]
    #[test]
    fn phase_from_complex() {
        assert_eq!(
            Phase(0x40),
            Phase::from(num_complex::Complex::new(0.0f32, 1.0))
        );
        assert_eq!(
            Phase(0x80),
            Phase::from(num_complex::Complex::new(-1.0f32, 0.0))
        );
    }
}
