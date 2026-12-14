use zerocopy::{Immutable, IntoBytes, KnownLayout, TryFromBytes, Unaligned, little_endian::U16};

use crate::{
    params::{NUM_BLOCKS_PER_LANE, TRANSDUCERS_PER_BLOCK},
    value::{Intensity, ModulationBank, PatternBank, Phase},
};

pub const PATTERN_MAX_SAMPLES: u16 = 1024;
pub const NUM_PATTERN_BANKS: u8 = 2;
pub const PATTERN_DIVIDER_SILENCED_MIN: u16 = 10;
pub const PATTERN_DIVIDER_HOLD: u16 = 0;
pub const PATTERN_REP_INFINITE: u16 = 0;

pub const PATTERN_DATA_SIZE: usize = NUM_BLOCKS_PER_LANE * TRANSDUCERS_PER_BLOCK;
pub const PATTERN_FUSED_LANE_SIZE: usize = 2 * PATTERN_DATA_SIZE;

#[repr(C)]
#[derive(Clone, Copy, TryFromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
pub struct WritePatternComponentRequest {
    pub bank: PatternBank,
    pub reserved: u8,
    pub index: U16,
}

const _: () = assert!(size_of::<WritePatternComponentRequest>() == 4);

/// A packed pattern sample carries the same header as a component write; only the meaning of the
/// per-transducer byte differs.
pub type WritePatternPackedRequest = WritePatternComponentRequest;

#[repr(C)]
#[derive(Clone, Copy, TryFromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
pub struct ConfigPatternRequest {
    pub bank: PatternBank,
    pub reserved: u8,
    pub divider: U16,
    pub size: U16,
    pub rep: U16,
}

const _: () = assert!(size_of::<ConfigPatternRequest>() == 8);

#[repr(C)]
#[derive(Clone, Copy, TryFromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
pub struct ChangePatternBankRequest {
    pub bank: PatternBank,
    pub transition_mode: u8,
}

const _: () = assert!(size_of::<ChangePatternBankRequest>() == 2);

pub type WritePatternFusedRequest = ChangePatternBankRequest;

#[repr(C)]
#[derive(Clone, Copy, TryFromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
pub struct ChangeModulationBankRequest {
    pub bank: ModulationBank,
    pub transition_mode: u8,
}

const _: () = assert!(size_of::<ChangeModulationBankRequest>() == 2);

#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[cfg_attr(any(feature = "impl-debug", test), derive(Debug))]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EmissionComponent {
    Phase,
    Intensity,
}

pub const PACKED_PHASE_MASK: u8 = 0xFC;
pub const PACKED_INTENSITY_MASK: u8 = 0x03;
pub const PACKED_INTENSITY_LEVELS: u8 = 4;
pub const PACKED_INTENSITY_STEP: u8 = 85;

#[must_use]
pub const fn pack_emission(phase: Phase, intensity: Intensity) -> u8 {
    let phase = phase.0.wrapping_add(2) & PACKED_PHASE_MASK;
    let level = ((intensity.0 as u16 * (PACKED_INTENSITY_LEVELS as u16 - 1) + 127) / 255) as u8;
    phase | level
}

#[must_use]
pub const fn unpack_emission(byte: u8) -> (Phase, Intensity) {
    (
        Phase(byte & PACKED_PHASE_MASK),
        Intensity((byte & PACKED_INTENSITY_MASK) * PACKED_INTENSITY_STEP),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packing_keeps_the_top_six_phase_bits_and_the_amplitude_level() {
        assert_eq!(pack_emission(Phase(0x00), Intensity(0x00)), 0x00);
        assert_eq!(pack_emission(Phase(0xFC), Intensity(0xFF)), 0xFF);
    }

    #[test]
    fn packing_rounds_the_phase_to_the_nearest_step_and_wraps() {
        assert_eq!(
            unpack_emission(pack_emission(Phase(0x01), Intensity(0))).0,
            Phase(0x00)
        );
        assert_eq!(
            unpack_emission(pack_emission(Phase(0x02), Intensity(0))).0,
            Phase(0x04)
        );
        assert_eq!(
            unpack_emission(pack_emission(Phase(0xFF), Intensity(0))).0,
            Phase(0x00)
        );
    }

    #[test]
    fn packing_rounds_the_intensity_to_the_nearest_of_four_levels() {
        for (raw, expected) in [
            (0u8, 0u8),
            (42, 0),
            (43, 85),
            (127, 85),
            (128, 170),
            (212, 170),
            (213, 255),
            (255, 255),
        ] {
            assert_eq!(
                unpack_emission(pack_emission(Phase(0), Intensity(raw))).1,
                Intensity(expected),
                "{raw}"
            );
        }
    }

    #[test]
    fn unpacking_a_packed_emission_is_a_fixed_point() {
        for byte in 0..=u8::MAX {
            let (phase, intensity) = unpack_emission(byte);
            assert_eq!(pack_emission(phase, intensity), byte);
        }
    }

    #[test]
    fn multi_byte_fields_are_little_endian_on_the_wire() {
        use zerocopy::IntoBytes;

        let req = ConfigPatternRequest {
            bank: crate::PatternBank::B1,
            reserved: 0,
            divider: 0x0201.into(),
            size: 0x0403.into(),
            rep: 0x0605.into(),
        };

        assert_eq!(req.as_bytes(), &[1, 0, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06]);
    }
}
