use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned, little_endian::U32};

#[repr(C)]
#[derive(Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
pub struct ReadSyncDiagResponse {
    pub realign_count: U32,
    pub first_wave_edges: U32,
    pub edges: U32,
    pub waves: U32,
    pub drive_flags: U32,
    pub loop_seq: U32,
    pub stuck_count: U32,
    pub snapshot_seq: U32,
    pub snapshot_age_us: U32,
    pub poll_count: U32,
    pub stage: u8,
    pub stuck_stage: u8,
}

impl ReadSyncDiagResponse {
    /// `first_wave_edges` until the device has counted the first wave after a realign.
    pub const FIRST_WAVE_PENDING: u32 = u32::MAX;

    pub const fn zeroed() -> Self {
        Self {
            realign_count: U32::ZERO,
            first_wave_edges: U32::ZERO,
            edges: U32::ZERO,
            waves: U32::ZERO,
            drive_flags: U32::ZERO,
            loop_seq: U32::ZERO,
            stuck_count: U32::ZERO,
            snapshot_seq: U32::ZERO,
            snapshot_age_us: U32::ZERO,
            poll_count: U32::ZERO,
            stage: 0,
            stuck_stage: 0,
        }
    }
}

const _: () = assert!(core::mem::size_of::<ReadSyncDiagResponse>() == 42);
