use num_enum::{FromPrimitive, IntoPrimitive};
use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned, little_endian::I32};

#[derive(Debug, Clone, Copy, PartialEq, Eq, FromPrimitive, IntoPrimitive)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[repr(u8)]
pub enum SyncState {
    #[num_enum(default)]
    FreeRun = 0,
    Locked = 1,
    Holdover = 2,
}

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[repr(C)]
pub struct SyncStatus {
    pub state: u8,
    pub enable_late_periods: u8,
    pub phase_err_ticks: I32,
}

const _: () = assert!(size_of::<SyncStatus>() == 6);

impl SyncStatus {
    pub const ZERO: Self = zerocopy::transmute!([0u8; 6]);

    pub fn state(&self) -> SyncState {
        SyncState::from(self.state)
    }
}
