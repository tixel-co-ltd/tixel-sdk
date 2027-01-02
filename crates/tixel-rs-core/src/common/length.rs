#[allow(non_camel_case_types)]
pub struct m;

#[allow(non_camel_case_types)]
pub struct mm;

#[derive(Clone, Copy, PartialEq, PartialOrd)]
pub struct Length {
    millimetres: f32,
}

impl core::fmt::Debug for Length {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{} mm", self.millimetres)
    }
}

impl Length {
    #[must_use]
    pub const fn from_mm(millimetres: f32) -> Self {
        Self { millimetres }
    }

    #[must_use]
    pub const fn from_m(metres: f32) -> Self {
        Self {
            millimetres: metres * 1000.0,
        }
    }

    #[must_use]
    pub const fn mm(self) -> f32 {
        self.millimetres
    }

    #[must_use]
    pub const fn m(self) -> f32 {
        self.millimetres / 1000.0
    }
}

impl core::ops::Mul<m> for f32 {
    type Output = Length;
    fn mul(self, _rhs: m) -> Self::Output {
        Length {
            millimetres: self * 1000.0,
        }
    }
}

impl core::ops::Mul<mm> for f32 {
    type Output = Length;
    fn mul(self, _rhs: mm) -> Self::Output {
        Length { millimetres: self }
    }
}

impl core::ops::Mul<m> for i32 {
    type Output = Length;
    fn mul(self, _rhs: m) -> Self::Output {
        Length {
            millimetres: self as f32 * 1000.0,
        }
    }
}

impl core::ops::Mul<mm> for i32 {
    type Output = Length;
    fn mul(self, _rhs: mm) -> Self::Output {
        Length {
            millimetres: self as f32,
        }
    }
}

impl core::ops::Mul<f32> for Length {
    type Output = Length;
    fn mul(self, rhs: f32) -> Self::Output {
        Length {
            millimetres: self.millimetres * rhs,
        }
    }
}

impl core::ops::Mul<Length> for f32 {
    type Output = Length;
    fn mul(self, rhs: Length) -> Self::Output {
        Length {
            millimetres: self * rhs.millimetres,
        }
    }
}

impl core::ops::Div<f32> for Length {
    type Output = Length;
    fn div(self, rhs: f32) -> Self::Output {
        Length {
            millimetres: self.millimetres / rhs,
        }
    }
}

impl core::ops::Add<Length> for Length {
    type Output = Length;
    fn add(self, rhs: Length) -> Self::Output {
        Length {
            millimetres: self.millimetres + rhs.millimetres,
        }
    }
}

impl core::ops::Sub<Length> for Length {
    type Output = Length;
    fn sub(self, rhs: Length) -> Self::Output {
        Length {
            millimetres: self.millimetres - rhs.millimetres,
        }
    }
}

impl core::ops::Neg for Length {
    type Output = Length;
    fn neg(self) -> Self::Output {
        Length {
            millimetres: -self.millimetres,
        }
    }
}
