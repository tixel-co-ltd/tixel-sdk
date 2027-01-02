use num_enum::TryFromPrimitive;
use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned, little_endian::U16};

use crate::array::{ArrayInstruction, ArrayTag};

#[derive(Debug, Clone, Copy, PartialEq, Eq, TryFromPrimitive)]
#[repr(u8)]
pub enum SilencerMode {
    Disabled = 0,
    UpdateRate = 1,
    CompletionSteps = 2,
}

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[repr(C)]
pub struct ConfigSilencer {
    pub mode: u8,
    _reserved: u8,
    pub phase: U16,
    pub intensity: U16,
}

impl ConfigSilencer {
    pub fn new(mode: SilencerMode, phase: u16, intensity: u16) -> Self {
        Self {
            mode: mode as u8,
            _reserved: 0,
            phase: phase.into(),
            intensity: intensity.into(),
        }
    }
}

impl ArrayInstruction for ConfigSilencer {
    const TAG: ArrayTag = ArrayTag::ConfigSilencer;
    type Response = ();
}
