mod array_clear;
mod array_echo;
mod array_heartbeat;
mod array_relay_diag;
mod array_sync_diag;
mod control;
mod device_info;
mod enumerate;
mod fault;
mod firmware;
mod firmware_config;
mod modulation;
mod output_mask;
mod pattern;
mod phase_correction;
mod pulse_width;
mod silencer;
mod sync;

pub use array_clear::{ArrayClear, ArrayClearDiag};
pub use array_echo::ArrayEcho;
pub use array_heartbeat::{ArrayHeartbeat, LaneHeartbeat};
pub use array_relay_diag::{ArrayReadRelayDiag, ArrayRelayDiag, LaneRelayDiag};
pub use array_sync_diag::{ArrayReadSyncDiag, ArraySyncDiag, LaneSyncDiag};
pub use control::{Echo, GatewayReboot, GatewayResetArray, ReleaseFailsafe};
pub use device_info::{ArrayReadDeviceInfo, LaneDeviceInfo, ReadDeviceInfo};
pub(crate) use enumerate::{
    AssignId, Discover, ResetId, UnblockDownstream, UnblockDownstreamOutput,
};
pub use enumerate::{ReadUnitInfo, ReadUnitInfoOutput};
pub use fault::{ArrayReadLastFault, FaultInfo, GatewayReadLastFault, LaneFaultInfo};
pub use firmware::{
    ArrayCheckFirmwareBuf, ArrayCommitFirmwareUpdate, ArrayFlashFirmware, ArrayInit,
    ArrayReadFirmwareVersion, ArrayUpdateFirmware, ArrayWriteFirmwareBuf, GatewayCheckFirmwareBuf,
    GatewayCommitFirmwareUpdate, GatewayFlashFirmware, GatewayUpdateFirmware,
    GatewayWriteFirmwareBuf, ReadFirmwareVersion,
};
pub use firmware_config::{FirmwareConfig, GatewayReadConfig, GatewaySetConfig};
pub use modulation::{ArrayConfigModulation, ArrayWriteModulationBuf};
pub use output_mask::{ArrayWriteOutputMask, ArrayWriteOutputMaskResponse};
pub use pattern::{
    ArrayChangePatternBank, ArrayConfigFociPattern, ArrayConfigFociTransducers, ArrayConfigPattern,
    ArrayPatternResponse, ArrayWritePatternFoci, ArrayWritePatternIntensity,
    ArrayWritePatternPacked, ArrayWritePatternPhase,
};
pub use phase_correction::{
    ArrayPhaseCorrection, ArrayReadPhaseCorrection, ArrayRestorePhaseCorrection,
    ArrayStorePhaseCorrection, ArrayWritePhaseCorrection, ArrayWritePhaseCorrectionResponse,
    LanePhaseCorrection,
};
pub use pulse_width::ArrayWritePulseWidthBuf;
pub use silencer::ArrayConfigSilencer;
pub(crate) use sync::GatewaySynchronize;
pub use sync::{ArrayRealign, EnableSync, EnableSyncAt, ReadSyncStatus};
pub use tixel_rs_core::protocol::Tag;

pub use tixel_protocol::{
    ARRAY_ECHO_DATA_MAX, ARRAY_ECHO_HEADER_LEN, ARRAY_ECHO_SLOT_MAX, ARRAY_ECHO_SLOTS,
    CLEAR_DIAG_ALL, CLEAR_DIAG_FAULT, CLEAR_DIAG_RELAY, CLEAR_DIAG_SYNC,
    ENABLE_SYNC_AT_MAX_LEAD_SEC, ENABLE_SYNC_AT_MIN_LEAD_SEC, FAULT_FILE_BUF_LEN, FaultKind,
    FocusWord, LANES_PER_UNIT, MAX_COORD_SHIFT, MAX_FOCI, MOD_DIVIDER_HOLD, MOD_DIVIDER_MIN,
    NUM_BLOCKS_PER_LANE, NUM_PATTERN_BANKS, OUTPUT_MASK_ALL_ON, OUTPUT_MASK_BLOCK_SIZE,
    OUTPUT_MASK_LANE_SIZE, OUTPUT_MASK_UNIT_SIZE, PACKED_INTENSITY_LEVELS, PACKED_INTENSITY_MASK,
    PACKED_INTENSITY_STEP, PACKED_PHASE_MASK, PATTERN_DIVIDER_HOLD, PATTERN_DIVIDER_SILENCED_MIN,
    PATTERN_MAX_SAMPLES, PHASE_CORRECTION_BLOCK_SIZE, PHASE_CORRECTION_LANE_SIZE,
    PHASE_CORRECTION_NONE, PHASE_CORRECTION_UNIT_SIZE, SILENCER_DEFAULT_COMPLETION_STEPS_INTENSITY,
    SILENCER_DEFAULT_COMPLETION_STEPS_PHASE, SILENCER_DEFAULT_MODE,
    SILENCER_MODE_FIXED_COMPLETION_TIME, SILENCER_MODE_FIXED_UPDATE_RATE,
    SILENCER_UPDATE_RATE_DISABLED, SyncState, SyncStatus, TRANSITION_MODE_EXT,
    TRANSITION_MODE_IMMEDIATE, TRANSITION_MODE_SYNC_IDX, pack_emission, unpack_emission,
};

use alloc::vec::Vec;
use core::net::Ipv6Addr;

crate::instruction_request!(read:
    ArrayChangePatternBank,
    ArrayConfigFociPattern,
    ArrayConfigFociTransducers,
    ArrayConfigPattern,
    ArrayEcho,
    ArrayHeartbeat,
    ArrayReadDeviceInfo,
    ArrayReadFirmwareVersion,
    ArrayReadLastFault,
    ArrayReadPhaseCorrection,
    ArrayReadRelayDiag,
    ArrayReadSyncDiag,
    ArrayWriteOutputMask,
    ArrayWritePatternFoci,
    ArrayWritePatternIntensity,
    ArrayWritePatternPacked,
    ArrayWritePatternPhase,
    ArrayWritePhaseCorrection,
    Echo,
    GatewayReadConfig,
    GatewayReadLastFault,
    ReadDeviceInfo,
    ReadFirmwareVersion,
    ReadSyncStatus,
    ReadUnitInfo,
);

crate::instruction_request!(ack:
    ArrayCheckFirmwareBuf,
    ArrayClear,
    ArrayClearDiag,
    ArrayCommitFirmwareUpdate,
    ArrayConfigModulation,
    ArrayConfigSilencer,
    ArrayFlashFirmware,
    ArrayInit,
    ArrayRealign,
    ArrayRestorePhaseCorrection,
    ArrayStorePhaseCorrection,
    ArrayUpdateFirmware,
    ArrayWriteFirmwareBuf,
    ArrayWriteModulationBuf,
    ArrayWritePulseWidthBuf,
    EnableSync,
    EnableSyncAt,
    GatewayCheckFirmwareBuf,
    GatewayCommitFirmwareUpdate,
    GatewayFlashFirmware,
    GatewayResetArray,
    GatewaySetConfig,
    GatewayWriteFirmwareBuf,
    ReleaseFailsafe,
);

crate::instruction_request!(ack_one: GatewayReboot, GatewayUpdateFirmware);

use bytes::{Bytes, BytesMut};
use tixel_rs_core::protocol::{ErrorKind, TixelHeader};

pub trait Response: Unpin {
    type Output;
    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError>;
}

impl Response for () {
    type Output = ();

    fn deserialize(&mut self, _frame: RxFrame) -> Result<Self::Output, HalError> {
        Ok(())
    }
}

pub trait Instruction {
    type Response: Response;

    fn tag() -> Tag;
    fn serialize(&self, buf: &mut BytesMut);
    fn create_response(&self) -> Self::Response;
}

pub struct Ack;

impl Response for Ack {
    type Output = ();

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        check_response_error(&frame)
    }
}

pub fn check_response_error(frame: &RxFrame) -> Result<(), HalError> {
    let kind = frame.header.error();
    match kind {
        ErrorKind::NoError => Ok(()),
        e if e.is_uart_error() => {
            let n = LANES_PER_UNIT.min(frame.payload.len());
            let lane_diag = frame.payload[..n]
                .iter()
                .copied()
                .map(ErrorKind::from)
                .collect();
            Err(HalError::RemoteUartError { kind: e, lane_diag })
        }
        e => Err(HalError::RemoteError(e)),
    }
}

#[derive(Debug)]
pub struct RxFrame {
    pub src_addr: Ipv6Addr,
    pub header: TixelHeader,
    pub payload: Bytes,
}

#[derive(Debug, Clone, thiserror::Error)]
#[non_exhaustive]
pub enum HalError {
    #[error("invalid response")]
    InvalidResponse,
    #[error("device returned error code {:#04x}", u8::from(*.0))]
    RemoteError(ErrorKind),
    #[error("device returned error code {:#04x}", u8::from(*kind))]
    RemoteUartError {
        kind: ErrorKind,
        lane_diag: Vec<ErrorKind>,
    },
}
