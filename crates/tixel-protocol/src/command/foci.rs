use bitfield_struct::bitfield;
use zerocopy::{
    FromBytes, Immutable, IntoBytes, KnownLayout, TryFromBytes, Unaligned, little_endian::U16,
};

use crate::params::TRANSDUCERS_PER_BLOCK;
use crate::value::PatternBank;

pub const MAX_FOCI: u8 = 8;
pub const MAX_COORD_SHIFT: u8 = 2;

/// A focus is one packed 64-bit word on the wire.
pub const FOCI_TRANSDUCER_TABLE_SIZE: usize = size_of::<FocusWord>() * TRANSDUCERS_PER_BLOCK;

pub const FOCUS_LSB_MM: f32 = 0.025;
pub const FOCUS_COORD_BITS: u32 = 18;
pub const FOCUS_COORD_LIMIT: i32 = (1 << (FOCUS_COORD_BITS - 1)) - 1;
pub const MAX_AXIS_DELTA_UNITS: u32 = 37_837;
pub const SOUND_SPEED_SCALE: f32 = 64.0;

#[repr(C)]
#[derive(Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
pub struct ConfigFociPatternRequest {
    pub num_foci: u8,
    pub coord_shift: u8,
    pub sound_speed: U16,
}

const _: () = assert!(size_of::<ConfigFociPatternRequest>() == 4);

#[repr(C)]
#[derive(Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
pub struct ConfigFociTransducersRequest {
    pub block_id: u8,
    pub reserved: u8,
}

const _: () = assert!(size_of::<ConfigFociTransducersRequest>() == 2);

#[repr(C)]
#[derive(Clone, Copy, TryFromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
pub struct WritePatternFociRequest {
    pub bank: PatternBank,
    pub count: u8,
    pub index: U16,
}

const _: () = assert!(size_of::<WritePatternFociRequest>() == 4);

#[bitfield(u64, debug = cfg(any(feature = "impl-debug", test)))]
pub struct FocusWord {
    #[bits(18)]
    pub x: i32,
    #[bits(18)]
    pub y: i32,
    #[bits(18)]
    pub z: i32,
    pub trailer: u8,
    #[bits(2)]
    __: u8,
}

const _: () = assert!(FocusWord::X_BITS as u32 == FOCUS_COORD_BITS);

impl FocusWord {
    #[must_use]
    pub fn read(bytes: &[u8]) -> Self {
        let mut raw = [0u8; size_of::<FocusWord>()];
        raw.copy_from_slice(&bytes[..size_of::<FocusWord>()]);
        Self::from_bits(u64::from_le_bytes(raw))
    }

    #[must_use]
    pub const fn to_le_bytes(self) -> [u8; size_of::<FocusWord>()] {
        self.into_bits().to_le_bytes()
    }
}

#[must_use]
pub const fn coord_shift_for(max_axis_delta_units: u32) -> Option<u8> {
    let mut shift = 0u8;
    while shift <= MAX_COORD_SHIFT {
        if max_axis_delta_units >> shift <= MAX_AXIS_DELTA_UNITS {
            return Some(shift);
        }
        shift += 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_packed_focus_round_trips_through_the_wire_word() {
        let word = FocusWord::new()
            .with_x(-1234)
            .with_y(5678)
            .with_z(FOCUS_COORD_LIMIT)
            .with_trailer(0xAB);
        let word = FocusWord::read(&word.to_le_bytes());
        assert_eq!(word.x(), -1234);
        assert_eq!(word.y(), 5678);
        assert_eq!(word.z(), FOCUS_COORD_LIMIT);
        assert_eq!(word.trailer(), 0xAB);
    }

    #[test]
    fn the_coordinate_fields_sit_where_the_wire_format_says() {
        assert_eq!(FocusWord::new().with_x(1).into_bits(), 1);
        assert_eq!(FocusWord::new().with_y(1).into_bits(), 1 << 18);
        assert_eq!(FocusWord::new().with_z(1).into_bits(), 1 << 36);
        assert_eq!(FocusWord::new().with_trailer(1).into_bits(), 1 << 54);
    }

    #[test]
    fn the_most_negative_coordinate_sign_extends() {
        let min = -(1 << (FOCUS_COORD_BITS - 1));
        assert_eq!(FocusWord::new().with_z(min).z(), min);
    }
}
