use core::num::NonZeroU16;

use crate::command::PATTERN_REP_INFINITE;

#[cfg_attr(feature = "defmt", derive(defmt::Format))]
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
            Self::Infinite => PATTERN_REP_INFINITE,
            Self::Finite(laps) => laps.get(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_infinite_wire_value_round_trips() {
        assert_eq!(LoopBehavior::Infinite.to_wire(), PATTERN_REP_INFINITE);
        assert_eq!(
            LoopBehavior::from_wire(PATTERN_REP_INFINITE),
            LoopBehavior::Infinite
        );
    }

    #[test]
    fn a_finite_count_round_trips() {
        for raw in [1, 2, 0xFFFF] {
            assert_eq!(LoopBehavior::from_wire(raw).to_wire(), raw);
        }
        assert_eq!(LoopBehavior::ONCE.to_wire(), 1);
    }
}
