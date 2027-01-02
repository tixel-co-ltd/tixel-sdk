use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned, little_endian::U16};

use crate::array::{ArrayInstruction, ArrayTag, TRANSDUCERS_PER_BLOCK};

const COORD_BITS: u32 = 18;

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[repr(transparent)]
pub struct FocusWord([u8; 8]);

impl FocusWord {
    pub const COORD_LIMIT: i32 = (1 << (COORD_BITS - 1)) - 1;

    pub fn new(position: [i32; 3], trailer: u8) -> Self {
        let coord = |axis: usize| u64::from(position[axis] as u32 & ((1 << COORD_BITS) - 1));
        let bits = coord(0)
            | coord(1) << COORD_BITS
            | coord(2) << (2 * COORD_BITS)
            | u64::from(trailer) << (3 * COORD_BITS);
        Self(bits.to_le_bytes())
    }

    pub fn position(self) -> [i32; 3] {
        let bits = u64::from_le_bytes(self.0);
        core::array::from_fn(|axis| {
            let coord = (bits >> (axis as u32 * COORD_BITS)) as u32;
            (coord << (u32::BITS - COORD_BITS)) as i32 >> (u32::BITS - COORD_BITS)
        })
    }

    pub fn trailer(self) -> u8 {
        (u64::from_le_bytes(self.0) >> (3 * COORD_BITS)) as u8
    }
}

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[repr(C)]
pub struct ConfigFociPattern {
    pub num_foci: u8,
    pub coord_shift: u8,
    pub sound_speed: U16,
}

impl ConfigFociPattern {
    pub const MAX_FOCI: u8 = 8;
    pub const MAX_COORD_SHIFT: u8 = 2;
    pub const MAX_AXIS_DELTA: u32 = 37_837;
    pub const COORD_LSB_MM: f32 = 0.025;
    pub const SOUND_SPEED_SCALE: f32 = 64.0;

    pub fn new(num_foci: u8, coord_shift: u8, sound_speed: u16) -> Self {
        Self {
            num_foci,
            coord_shift,
            sound_speed: sound_speed.into(),
        }
    }
}

impl ArrayInstruction for ConfigFociPattern {
    const TAG: ArrayTag = ArrayTag::ConfigFociPattern;
    type Response = ();
}

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[repr(C)]
pub struct ConfigFociTransducers {
    pub block: u8,
    pub positions: [FocusWord; TRANSDUCERS_PER_BLOCK],
}

impl ArrayInstruction for ConfigFociTransducers {
    const TAG: ArrayTag = ArrayTag::ConfigFociTransducers;
    type Response = ();
}

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[repr(C)]
pub struct WritePatternFoci {
    pub bank: u8,
    pub num_samples: u8,
    pub index: U16,
    pub foci: [FocusWord; Self::MAX_FOCUS_WORDS],
}

impl WritePatternFoci {
    pub const MAX_FOCUS_WORDS: usize = 17;

    pub fn new(bank: u8, index: u16, num_samples: u8, foci: &[FocusWord]) -> Self {
        let mut words = [FocusWord([0; 8]); Self::MAX_FOCUS_WORDS];
        words[..foci.len()].copy_from_slice(foci);
        Self {
            bank,
            num_samples,
            index: index.into(),
            foci: words,
        }
    }
}

impl ArrayInstruction for WritePatternFoci {
    const TAG: ArrayTag = ArrayTag::WritePatternFoci;
    type Response = ();
}
