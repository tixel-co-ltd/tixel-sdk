use zerocopy::{Immutable, IntoBytes, KnownLayout, TryFromBytes, Unaligned};

pub const PACKED_PHASE_MASK: u8 = 0xFC;
pub const PACKED_INTENSITY_MASK: u8 = 0x03;
pub const PACKED_INTENSITY_LEVELS: u8 = 4;
pub const PACKED_INTENSITY_STEP: u8 = 85;

#[repr(C)]
#[cfg_attr(test, derive(Debug))]
#[derive(
    Clone, Copy, PartialEq, Eq, Default, TryFromBytes, IntoBytes, Immutable, KnownLayout, Unaligned,
)]
pub struct Drive {
    pub phase: u8,
    pub intensity: u8,
}

impl Drive {
    pub const NULL: Self = Self {
        phase: u8::MIN,
        intensity: u8::MIN,
    };

    pub fn pack(&self) -> u8 {
        let phase = self.phase.wrapping_add(2) & PACKED_PHASE_MASK;
        let level =
            ((self.intensity as u16 * (PACKED_INTENSITY_LEVELS as u16 - 1) + 127) / 255) as u8;
        phase | level
    }

    pub fn unpack(byte: u8) -> Self {
        Self {
            phase: byte & PACKED_PHASE_MASK,
            intensity: (byte & PACKED_INTENSITY_MASK) * PACKED_INTENSITY_STEP,
        }
    }
}
