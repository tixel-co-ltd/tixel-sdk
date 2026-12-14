use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned, little_endian::U16};

pub const SILENCER_MODE_FIXED_UPDATE_RATE: u8 = 0;
pub const SILENCER_MODE_FIXED_COMPLETION_TIME: u8 = 1;
pub const SILENCER_MODE_MAX: u8 = SILENCER_MODE_FIXED_COMPLETION_TIME;

pub const SILENCER_UPDATE_RATE_DISABLED: u16 = 0xFF00;

pub const SILENCER_FLAG_STRICT_MODE: u8 = 1 << 0;
pub const SILENCER_FLAGS_MASK: u8 = SILENCER_FLAG_STRICT_MODE;

pub const SILENCER_DEFAULT_MODE: u8 = SILENCER_MODE_FIXED_COMPLETION_TIME;
pub const SILENCER_DEFAULT_COMPLETION_STEPS_PHASE: u16 = 40;
pub const SILENCER_DEFAULT_COMPLETION_STEPS_INTENSITY: u16 = 10;

#[repr(C)]
#[derive(Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
pub struct ConfigSilencerRequest {
    pub mode: u8,
    pub flags: u8,
    pub phase_value: U16,
    pub intensity_value: U16,
}

const _: () = assert!(size_of::<ConfigSilencerRequest>() == 6);
