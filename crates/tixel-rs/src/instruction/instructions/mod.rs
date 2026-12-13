mod array_clear;
mod array_echo;
mod array_fault;
mod array_firmware;
mod array_heartbeat;
mod array_relay_diag;
mod array_reset;
mod array_sync_diag;
mod assign_id;
mod bump_mac_salt;
mod device_info;
mod discover;
mod echo;
mod fault;
mod firmware_config;
mod gateway_fault;
mod gateway_firmware;
mod gateway_reboot;
mod modulation;
mod output_mask;
mod pattern;
mod phase_correction;
mod pulse_width;
mod read_firmware_version;
mod read_unit_info;
mod release_failsafe;
mod reset_id;
mod silencer;
mod sync;
mod unblock_downstream;

pub use array_clear::{ArrayClear, ArrayClearDiag};
pub use array_echo::ArrayEcho;
pub use array_fault::{ArrayReadLastFault, LaneFaultInfo};
pub use array_firmware::{
    ArrayCheckFirmwareBuf, ArrayCommitFirmwareUpdate, ArrayFlashFirmware, ArrayInit,
    ArrayReadFirmwareVersion, ArrayUpdateFirmware, ArrayWriteFirmwareBuf,
};
pub use array_heartbeat::{ArrayHeartbeat, LaneHeartbeat};
pub use array_relay_diag::{ArrayReadRelayDiag, ArrayRelayDiag, LaneRelayDiag};
pub use array_reset::GatewayResetArray;
pub use array_sync_diag::{ArrayReadSyncDiag, ArraySyncDiag, LaneSyncDiag};
pub(crate) use assign_id::AssignId;
pub use bump_mac_salt::BumpMacSalt;
pub use device_info::{ArrayReadDeviceInfo, LaneDeviceInfo, ReadDeviceInfo};
pub(crate) use discover::Discover;
pub use echo::Echo;
pub use fault::FaultInfo;
pub use firmware_config::{FirmwareConfig, GatewayReadConfig, GatewaySetConfig};
pub use gateway_fault::GatewayReadLastFault;
pub use gateway_firmware::{
    GatewayCheckFirmwareBuf, GatewayCommitFirmwareUpdate, GatewayFlashFirmware,
    GatewayUpdateFirmware, GatewayWriteFirmwareBuf,
};
pub use gateway_reboot::GatewayReboot;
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
pub use read_firmware_version::ReadFirmwareVersion;
pub use read_unit_info::{ReadUnitInfo, ReadUnitInfoOutput};
pub use release_failsafe::ReleaseFailsafe;
pub(crate) use reset_id::ResetId;
pub use silencer::ArrayConfigSilencer;
pub use sync::{ArrayRealign, EnableSync, EnableSyncAt, ReadSyncStatus};
pub use tixel_rs_core::protocol::Tag;
pub(crate) use unblock_downstream::{UnblockDownstream, UnblockDownstreamOutput};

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
