use alloc::vec::Vec;
use bytes::BytesMut;
use tixel_protocol::{DeviceBlock, LaneMap, NUM_DEVICES_PER_LANE, ReadSyncDiagResponse};
use zerocopy::FromBytes;

use crate::{
    instruction::HalError,
    instruction::RxFrame,
    instruction::{Instruction, Response, Tag},
};
use tixel_rs_core::protocol::ErrorKind;

#[derive(Debug, Clone, Copy)]
pub struct ArraySyncDiag {
    pub status: Option<ErrorKind>,
    pub realign_count: u32,
    pub first_wave_edges: u32,
    pub edges: u32,
    pub waves: u32,
    pub drive_flags: u32,
    pub loop_seq: u32,
    pub stuck_count: u32,
    pub snapshot_seq: u32,
    pub snapshot_age_us: u32,
    pub poll_count: u32,
    pub stage: u8,
    pub stuck_stage: u8,
}

impl From<&DeviceBlock<ReadSyncDiagResponse>> for ArraySyncDiag {
    fn from(block: &DeviceBlock<ReadSyncDiagResponse>) -> Self {
        let wire = &block.body;
        Self {
            status: block.status(),
            realign_count: wire.realign_count.get(),
            first_wave_edges: wire.first_wave_edges.get(),
            edges: wire.edges.get(),
            waves: wire.waves.get(),
            drive_flags: wire.drive_flags.get(),
            loop_seq: wire.loop_seq.get(),
            stuck_count: wire.stuck_count.get(),
            snapshot_seq: wire.snapshot_seq.get(),
            snapshot_age_us: wire.snapshot_age_us.get(),
            poll_count: wire.poll_count.get(),
            stage: wire.stage,
            stuck_stage: wire.stuck_stage,
        }
    }
}

impl ArraySyncDiag {
    pub const FIRST_WAVE_PENDING: u32 = ReadSyncDiagResponse::FIRST_WAVE_PENDING;

    /// A snapshot older than this means the device's drive loop is not running.
    pub const SNAPSHOT_FRESH_LIMIT_US: u32 = 10_000;

    pub fn is_present(&self) -> bool {
        self.status.is_some()
    }

    pub fn is_ok(&self) -> bool {
        self.status == Some(ErrorKind::NoError)
    }

    pub fn first_wave_valid(&self) -> bool {
        self.first_wave_edges != Self::FIRST_WAVE_PENDING
    }

    pub fn snapshot_fresh(&self) -> bool {
        self.snapshot_seq != 0 && self.snapshot_age_us <= Self::SNAPSHOT_FRESH_LIMIT_US
    }
}

impl core::fmt::Display for ArraySyncDiag {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self.status {
            None => return write!(f, "no response"),
            Some(ErrorKind::NoError) => {}
            Some(status) => return write!(f, "{status:?}"),
        }
        write!(
            f,
            "stage={} realign={} waves={} edges={} loop_seq={} poll={} age={}us",
            self.stage,
            self.realign_count,
            self.waves,
            self.edges,
            self.loop_seq,
            self.poll_count,
            self.snapshot_age_us,
        )?;
        if self.first_wave_valid() {
            write!(f, " first_wave={}", self.first_wave_edges)?;
        } else {
            write!(f, " first_wave=pending")?;
        }
        if !self.snapshot_fresh() {
            write!(f, " (stale)")?;
        }
        if self.stuck_count != 0 {
            write!(f, " stuck={}@{}", self.stuck_count, self.stuck_stage)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct LaneSyncDiag {
    pub status: ErrorKind,
    pub devices: [ArraySyncDiag; NUM_DEVICES_PER_LANE],
}

pub struct ArrayReadSyncDiag;

pub struct ArrayReadSyncDiagResponse;

impl Instruction for ArrayReadSyncDiag {
    type Response = ArrayReadSyncDiagResponse;

    fn tag() -> Tag {
        Tag::ArrayReadSyncDiag
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        ArrayReadSyncDiagResponse
    }
}

impl Response for ArrayReadSyncDiagResponse {
    type Output = Vec<LaneSyncDiag>;

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        let (lanes, _) =
            <LaneMap<DeviceBlock<ReadSyncDiagResponse>>>::ref_from_prefix(&frame.payload)
                .map_err(|_| HalError::InvalidResponse)?;
        Ok(lanes
            .iter()
            .map(|lane| LaneSyncDiag {
                status: lane.status(),
                devices: core::array::from_fn(|dev| ArraySyncDiag::from(&lane.devices[dev])),
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn diag(
        status: u8,
        snapshot_seq: u32,
        snapshot_age_us: u32,
        first_wave_edges: u32,
    ) -> ArraySyncDiag {
        let block = DeviceBlock {
            status,
            body: ReadSyncDiagResponse {
                snapshot_seq: snapshot_seq.into(),
                snapshot_age_us: snapshot_age_us.into(),
                first_wave_edges: first_wave_edges.into(),
                ..ReadSyncDiagResponse::zeroed()
            },
        };
        ArraySyncDiag::from(&block)
    }

    #[test]
    fn a_status_of_zero_means_the_device_did_not_answer() {
        let absent = diag(0, 1, 0, 0);
        assert_eq!(absent.status, None);
        assert!(!absent.is_present());
        assert!(!absent.is_ok());
    }

    #[test]
    fn a_device_that_answered_with_an_error_is_present_but_not_ok() {
        let failed = diag(u8::from(ErrorKind::UartTimeout), 1, 0, 0);
        assert_eq!(failed.status, Some(ErrorKind::UartTimeout));
        assert!(failed.is_present());
        assert!(!failed.is_ok());
    }

    #[test]
    fn an_unassigned_error_code_still_counts_as_a_response() {
        let unknown = diag(0x7E, 1, 0, 0);
        assert_eq!(unknown.status, Some(ErrorKind::Unknown));
        assert!(unknown.is_present());
    }

    #[test]
    fn a_snapshot_is_fresh_while_it_is_published_and_within_the_age_limit() {
        const OK: u8 = 0x01;
        assert!(!diag(OK, 0, 0, 0).snapshot_fresh());
        assert!(diag(OK, 1, ArraySyncDiag::SNAPSHOT_FRESH_LIMIT_US, 0).snapshot_fresh());
        assert!(!diag(OK, 1, ArraySyncDiag::SNAPSHOT_FRESH_LIMIT_US + 1, 0).snapshot_fresh());
    }

    #[test]
    fn the_first_wave_is_valid_once_it_leaves_the_pending_sentinel() {
        const OK: u8 = 0x01;
        assert!(!diag(OK, 1, 0, ArraySyncDiag::FIRST_WAVE_PENDING).first_wave_valid());
        assert!(diag(OK, 1, 0, 0).first_wave_valid());
    }
}
