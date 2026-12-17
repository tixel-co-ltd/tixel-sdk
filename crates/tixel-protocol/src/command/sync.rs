use zerocopy::{
    FromBytes, Immutable, IntoBytes, KnownLayout, TryFromBytes, Unaligned,
    little_endian::{I32, U32},
};

pub const SYNC_ENABLE_OFFSET: u32 = 183_376;
pub const SYNC_U_PERIOD_TICKS: u32 = 4500;

pub const SYNC_STATUS_FLAG_STOPPED: u8 = 0b0000_0001;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, TryFromBytes, IntoBytes, Immutable, KnownLayout, Unaligned,
)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[repr(u8)]
pub enum SyncState {
    FreeRun = 0,
    Locked = 1,
    Holdover = 2,
}

impl SyncState {
    pub const fn from_wire(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::FreeRun),
            1 => Some(Self::Locked),
            2 => Some(Self::Holdover),
            _ => None,
        }
    }

    pub const fn to_wire(self) -> u8 {
        self as u8
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, TryFromBytes, IntoBytes, Immutable, KnownLayout, Unaligned,
)]
#[repr(C)]
pub struct SyncStatus {
    pub state: SyncState,
    pub stopped_by_sync_loss: bool,
    pub enable_late_periods: u8,
    pub enable_seq: u8,
    pub lock_streak: U32,
    pub phase_err_ticks: I32,
    pub pps_edge_count: U32,
    pub holdover_seconds: U32,
    pub sync_loss_stops: U32,
    pub phc_sec: U32,
    pub phc_ns: U32,
}

const _: () = assert!(size_of::<SyncStatus>() == 32);

/// `EnableSync` carries the requested `sync_u` state; any non-zero value enables it.
#[repr(C)]
#[derive(Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
pub struct EnableSyncRequest {
    pub enabled: u8,
}

const _: () = assert!(size_of::<EnableSyncRequest>() == 1);

impl EnableSyncRequest {
    pub const fn new(enabled: bool) -> Self {
        Self {
            enabled: enabled as u8,
        }
    }

    pub const fn enabled(&self) -> bool {
        self.enabled != 0
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned,
)]
#[repr(C)]
pub struct SynchronizeResponse {
    pub edge_sec: U32,
    pub late_periods: u8,
    pub reserved: [u8; 3],
}

const _: () = assert!(size_of::<SynchronizeResponse>() == 8);

impl SynchronizeResponse {
    pub const fn new(edge_sec: u32, late_periods: u8) -> Self {
        Self {
            edge_sec: U32::new(edge_sec),
            late_periods,
            reserved: [0; 3],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sync_status_serializes_to_the_wire_layout() {
        let status = SyncStatus {
            state: SyncState::Holdover,
            stopped_by_sync_loss: true,
            enable_late_periods: 2,
            enable_seq: 9,
            lock_streak: 7.into(),
            phase_err_ticks: (-21).into(),
            pps_edge_count: 1234.into(),
            holdover_seconds: 12.into(),
            sync_loss_stops: 1.into(),
            phc_sec: 99.into(),
            phc_ns: 500.into(),
        };
        let out = status.as_bytes();
        assert_eq!(SyncState::from_wire(out[0]), Some(SyncState::Holdover));
        assert_eq!(out[1], SYNC_STATUS_FLAG_STOPPED);
        assert_eq!(out[2], 2);
        assert_eq!(out[3], 9);
        assert_eq!(i32::from_le_bytes(out[8..12].try_into().unwrap()), -21);
        assert_eq!(u32::from_le_bytes(out[24..28].try_into().unwrap()), 99);
    }
}
