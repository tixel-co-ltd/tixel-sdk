use tixel_protocol::value::Phase;

#[allow(non_camel_case_types)]
pub struct deg;

#[allow(non_camel_case_types)]
pub struct rad;

#[repr(C)]
#[derive(Clone, Copy, PartialEq)]
pub struct Angle {
    radian: f32,
}

impl core::fmt::Debug for Angle {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{} rad", self.radian)
    }
}

impl Angle {
    pub const ZERO: Self = Self { radian: 0.0 };

    #[must_use]
    pub const fn from_rad(radian: f32) -> Self {
        Self { radian }
    }

    #[must_use]
    pub const fn from_deg(degree: f32) -> Self {
        Self {
            radian: degree.to_radians(),
        }
    }

    #[must_use]
    pub const fn rad(self) -> f32 {
        self.radian
    }

    #[must_use]
    pub const fn deg(self) -> f32 {
        self.radian.to_degrees()
    }
}

impl core::ops::Mul<deg> for f32 {
    type Output = Angle;
    fn mul(self, _rhs: deg) -> Self::Output {
        Self::Output::from_deg(self)
    }
}

impl core::ops::Mul<rad> for f32 {
    type Output = Angle;
    fn mul(self, _rhs: rad) -> Self::Output {
        Self::Output::from_rad(self)
    }
}

impl core::ops::Mul<deg> for i32 {
    type Output = Angle;
    fn mul(self, _rhs: deg) -> Self::Output {
        Self::Output::from_deg(self as f32)
    }
}

impl core::ops::Mul<rad> for i32 {
    type Output = Angle;
    fn mul(self, _rhs: rad) -> Self::Output {
        Self::Output::from_rad(self as f32)
    }
}

impl core::ops::Neg for Angle {
    type Output = Angle;
    fn neg(self) -> Self::Output {
        Angle {
            radian: -self.radian,
        }
    }
}

impl core::ops::Add<Angle> for Angle {
    type Output = Angle;
    fn add(self, rhs: Angle) -> Self::Output {
        Angle {
            radian: self.radian + rhs.radian,
        }
    }
}

impl core::ops::Sub<Angle> for Angle {
    type Output = Angle;
    fn sub(self, rhs: Angle) -> Self::Output {
        Angle {
            radian: self.radian - rhs.radian,
        }
    }
}

impl core::ops::Mul<f32> for Angle {
    type Output = Angle;
    fn mul(self, rhs: f32) -> Self::Output {
        Angle {
            radian: self.radian * rhs,
        }
    }
}

impl core::ops::Div<f32> for Angle {
    type Output = Angle;
    fn div(self, rhs: f32) -> Self::Output {
        Angle {
            radian: self.radian / rhs,
        }
    }
}

impl core::ops::Mul<Angle> for f32 {
    type Output = Angle;
    fn mul(self, rhs: Angle) -> Self::Output {
        Angle {
            radian: rhs.radian * self,
        }
    }
}

impl core::ops::AddAssign for Angle {
    fn add_assign(&mut self, rhs: Angle) {
        self.radian += rhs.radian;
    }
}

impl core::ops::SubAssign for Angle {
    fn sub_assign(&mut self, rhs: Angle) {
        self.radian -= rhs.radian;
    }
}

impl core::ops::MulAssign<f32> for Angle {
    fn mul_assign(&mut self, rhs: f32) {
        self.radian *= rhs;
    }
}

impl core::ops::DivAssign<f32> for Angle {
    fn div_assign(&mut self, rhs: f32) {
        self.radian /= rhs;
    }
}

impl From<Angle> for Phase {
    #[inline]
    fn from(v: Angle) -> Self {
        Self::from_rad(v.rad())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dbg() {
        assert_eq!(format!("{:?}", 1.0 * rad), "1 rad");
    }

    #[test]
    fn integer_literals() {
        assert_eq!(90.0 * deg, 90 * deg);
        assert_eq!(-180.0 * deg, -180 * deg);
        assert_eq!(2.0 * rad, 2 * rad);
    }

    #[test]
    fn ops() {
        let mut a = 1.0 * rad;
        let b = 2.0 * rad;

        crate::assert_close!((-a).rad(), -1.0);
        crate::assert_close!((a + b).rad(), 3.0);
        crate::assert_close!((a - b).rad(), -1.0);
        crate::assert_close!((a * 2.0).rad(), 2.0);
        crate::assert_close!((a / 2.0).rad(), 0.5);
        crate::assert_close!((2.0 * a).rad(), 2.0);

        a += b;
        crate::assert_close!(a.rad(), 3.0);
        a -= b;
        crate::assert_close!(a.rad(), 1.0);
        a *= 2.0;
        crate::assert_close!(a.rad(), 2.0);
        a /= 2.0;
        crate::assert_close!(a.rad(), 1.0);
    }

    #[test]
    fn phase_from_angle() {
        use core::f32::consts::{FRAC_PI_2, PI};

        assert_eq!(Phase(0x00), Phase::from(0.0 * rad));
        assert_eq!(Phase(0x80), Phase::from(PI * rad));
        assert_eq!(Phase(0x40), Phase::from(FRAC_PI_2 * rad));
        assert_eq!(Phase(0xC0), Phase::from(-FRAC_PI_2 * rad));
        assert_eq!(Phase(0x00), Phase::from(2.0 * PI * rad));
        assert_eq!(Phase(0xFF), Phase::from(-2.0 * PI / 256.0 * rad));
    }
}
