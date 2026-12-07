use zerocopy::{Immutable, IntoBytes, KnownLayout, TryFromBytes, Unaligned, little_endian::U16};

use crate::value::ModulationBank;

pub const NUM_MOD_BANKS: u8 = 2;
pub const MOD_DIVIDER_MIN: u16 = 1;
pub const MOD_DIVIDER_HOLD: u16 = 0;

#[must_use]
pub const fn is_mod_divider_valid(divider: u16) -> bool {
    divider == MOD_DIVIDER_HOLD || divider >= MOD_DIVIDER_MIN
}

#[repr(C)]
#[derive(Clone, Copy, TryFromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
pub struct ConfigModulationRequest {
    pub bank: ModulationBank,
    pub reserved: u8,
    pub size: U16,
    pub divider: U16,
    pub rep: U16,
}

const _: () = assert!(core::mem::size_of::<ConfigModulationRequest>() == 8);
