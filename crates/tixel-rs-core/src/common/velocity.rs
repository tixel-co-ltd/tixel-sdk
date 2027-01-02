use super::length::Length;

#[allow(non_camel_case_types)]
pub struct s;

#[derive(Clone, Copy, PartialEq, PartialOrd)]
pub struct Velocity {
    mm_per_s: f32,
}

impl core::fmt::Debug for Velocity {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{} mm/s", self.mm_per_s)
    }
}

impl Velocity {
    #[must_use]
    pub const fn from_mm_s(mm_per_s: f32) -> Self {
        Self { mm_per_s }
    }

    #[must_use]
    pub const fn from_m_s(m_per_s: f32) -> Self {
        Self {
            mm_per_s: m_per_s * 1000.0,
        }
    }

    #[must_use]
    pub const fn mm_s(self) -> f32 {
        self.mm_per_s
    }

    #[must_use]
    pub const fn m_s(self) -> f32 {
        self.mm_per_s / 1000.0
    }
}

impl core::ops::Div<s> for Length {
    type Output = Velocity;
    fn div(self, _rhs: s) -> Self::Output {
        Velocity {
            mm_per_s: self.mm(),
        }
    }
}
