use core::num::NonZeroU16;

#[cfg_attr(any(feature = "impl-debug", test), derive(Debug))]
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum LoopBehavior {
    #[default]
    Infinite,
    Finite(NonZeroU16),
}

impl LoopBehavior {
    pub const ONCE: Self = Self::Finite(NonZeroU16::MIN);

    #[must_use]
    pub const fn from_wire(raw: u16) -> Self {
        match NonZeroU16::new(raw) {
            Some(laps) => Self::Finite(laps),
            None => Self::Infinite,
        }
    }

    #[must_use]
    pub const fn to_wire(self) -> u16 {
        match self {
            Self::Infinite => 0x00,
            Self::Finite(laps) => laps.get(),
        }
    }
}
