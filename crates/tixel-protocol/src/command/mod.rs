mod buf;
mod clear;
mod device_info;
mod echo;
mod fault;
mod firmware;
mod foci;
mod gateway_config;
mod modulation;
mod output_mask;
mod pattern;
mod phase_correction;
mod pulse_width;
mod relay_diag;
mod silencer;
mod sync;
mod sync_diag;
mod unit_info;

pub use buf::{ARRAY_WRITE_BUF_MAX_CHUNK, GATEWAY_WRITE_BUF_MAX_CHUNK, WriteBufRequest};
pub use clear::{
    CLEAR_DIAG_ALL, CLEAR_DIAG_FAULT, CLEAR_DIAG_RELAY, CLEAR_DIAG_SYNC, ClearDiagRequest,
};
pub use device_info::{ARRAY_UID_LEN, ArrayDeviceInfo, DeviceInfoResponse, GATEWAY_UID_LEN};
pub use echo::{ARRAY_ECHO_DATA_MAX, ARRAY_ECHO_HEADER_LEN, ARRAY_ECHO_SLOT_MAX, ARRAY_ECHO_SLOTS};
pub use fault::{
    BOOT_ERROR_BAD_MAGIC, BOOT_ERROR_FLASH, BOOT_ERROR_INVALID_IMAGE, FAULT_FILE_BUF_LEN,
    FAULT_KIND_BOOTLOADER_PREPARE, FAULT_KIND_CLOCK_MISMATCH, FAULT_KIND_CORE1_HARDFAULT,
    FAULT_KIND_CORE1_PANIC, FAULT_KIND_CORE1_SPURIOUS_IRQ, FAULT_KIND_HARDFAULT, FAULT_KIND_NONE,
    FAULT_KIND_PANIC, FAULT_KIND_SPURIOUS_IRQ, FAULT_KIND_WATCHDOG_RESET, FaultKind,
    ReadLastFaultResponse,
};
pub use firmware::{
    CheckFirmwareBufRequest, FlashFirmwareRequest, ReadFirmwareVersionResponse,
    WriteFirmwareBufRequest,
};
pub use foci::{
    ConfigFociPatternRequest, ConfigFociTransducersRequest, FOCI_TRANSDUCER_TABLE_SIZE,
    FOCUS_COORD_BITS, FOCUS_COORD_LIMIT, FOCUS_LSB_MM, FocusWord, MAX_AXIS_DELTA_UNITS,
    MAX_COORD_SHIFT, MAX_FOCI, SOUND_SPEED_SCALE, WritePatternFociRequest, coord_shift_for,
};
pub use gateway_config::{GatewayConfigPayload, WATCHDOG_TIMEOUT_MS};
pub use modulation::{ConfigModulationRequest, MOD_DIVIDER_HOLD, MOD_DIVIDER_MIN, NUM_MOD_BANKS};
pub use output_mask::{
    OUTPUT_MASK_ALL_ON, OUTPUT_MASK_BLOCK_SIZE, OUTPUT_MASK_LANE_SIZE, OUTPUT_MASK_UNIT_SIZE,
};
pub use pattern::{
    ChangeModulationBankRequest, ChangePatternBankRequest, ConfigPatternRequest, EmissionComponent,
    NUM_PATTERN_BANKS, PACKED_INTENSITY_LEVELS, PACKED_INTENSITY_MASK, PACKED_INTENSITY_STEP,
    PACKED_PHASE_MASK, PATTERN_DATA_SIZE, PATTERN_DIVIDER_HOLD, PATTERN_DIVIDER_SILENCED_MIN,
    PATTERN_FUSED_LANE_SIZE, PATTERN_MAX_SAMPLES, PATTERN_REP_INFINITE,
    WritePatternComponentRequest, WritePatternFusedRequest, WritePatternPackedRequest,
    pack_emission, unpack_emission,
};
pub use phase_correction::{
    PHASE_CORRECTION_BLOCK_SIZE, PHASE_CORRECTION_LANE_SIZE, PHASE_CORRECTION_NONE,
    PHASE_CORRECTION_UNIT_SIZE, ReadPhaseCorrectionResponse,
};
pub use pulse_width::{MAX_PULSE_WIDTH, PWE_TABLE_SIZE};
pub use relay_diag::{
    RELAY_CODE_NONE, RELAY_DIRECTION_DOWNSTREAM, RELAY_DIRECTION_UPSTREAM, RELAY_DIRECTIONS,
    RELAY_ERROR_KINDS, RELAY_ERROR_SLOTS, RELAY_KIND_OVERSIZED, RELAY_KIND_READ, RELAY_KIND_RUNT,
    RELAY_KIND_WRITE, ReadRelayDiagResponse, RelayDirection, RelayErrorKind, decode_relay_code,
    relay_code,
};
pub use silencer::{
    ConfigSilencerRequest, SILENCER_DEFAULT_COMPLETION_STEPS_INTENSITY,
    SILENCER_DEFAULT_COMPLETION_STEPS_PHASE, SILENCER_DEFAULT_MODE, SILENCER_FLAG_STRICT_MODE,
    SILENCER_FLAGS_MASK, SILENCER_MODE_FIXED_COMPLETION_TIME, SILENCER_MODE_FIXED_UPDATE_RATE,
    SILENCER_MODE_MAX, SILENCER_UPDATE_RATE_DISABLED,
};
pub use sync::{
    ENABLE_SYNC_AT_MAX_LEAD_SEC, ENABLE_SYNC_AT_MIN_LEAD_SEC, EnableSyncAtWire, EnableSyncRequest,
    SYNC_ENABLE_OFFSET, SYNC_STATUS_FLAG_STOPPED, SYNC_U_PERIOD_TICKS, SyncState, SyncStatus,
};
pub use sync_diag::ReadSyncDiagResponse;
pub use unit_info::{
    AssignIdRequest, BumpMacSaltRequest, DOWNSTREAM_BLOCKED_FLAG, DOWNSTREAM_LINK_FLAG,
    DownstreamFlagsResponse, FAILSAFE_FLAG, UnitInfoResponse,
};

#[cfg(test)]
mod layout {
    use super::*;

    /// The Gateway forwards these payloads to the Array Modules byte for byte, so their size is
    /// part of the protocol and not free to change.
    #[test]
    fn request_payloads_keep_their_wire_size() {
        assert_eq!(size_of::<WritePatternComponentRequest>(), 4);
        assert_eq!(size_of::<WritePatternPackedRequest>(), 4);
        assert_eq!(size_of::<ConfigPatternRequest>(), 8);
        assert_eq!(size_of::<ChangePatternBankRequest>(), 2);
        assert_eq!(size_of::<ChangeModulationBankRequest>(), 2);
        assert_eq!(size_of::<ClearDiagRequest>(), 1);
        assert_eq!(size_of::<ConfigFociPatternRequest>(), 4);
        assert_eq!(size_of::<ConfigFociTransducersRequest>(), 2);
        assert_eq!(size_of::<WritePatternFociRequest>(), 4);
        assert_eq!(size_of::<ConfigModulationRequest>(), 8);
        assert_eq!(size_of::<ConfigSilencerRequest>(), 6);
        assert_eq!(size_of::<WriteBufRequest>(), 6);
        assert_eq!(size_of::<CheckFirmwareBufRequest>(), 4);
        assert_eq!(size_of::<FlashFirmwareRequest>(), 4);
        assert_eq!(size_of::<ReadFirmwareVersionResponse>(), 4);
        assert_eq!(size_of::<UnitInfoResponse>(), 6);
        assert_eq!(size_of::<DeviceInfoResponse>(), 16);
        assert_eq!(size_of::<ArrayDeviceInfo>(), 12);
        assert_eq!(size_of::<BumpMacSaltRequest>(), 1);
        assert_eq!(size_of::<DownstreamFlagsResponse>(), 1);
        assert_eq!(size_of::<ReadLastFaultResponse>(), 64);
        assert_eq!(size_of::<ReadSyncDiagResponse>(), 42);
        assert_eq!(size_of::<ReadPhaseCorrectionResponse>(), 14);
        assert_eq!(size_of::<SyncStatus>(), 36);
        assert_eq!(size_of::<GatewayConfigPayload>(), 48);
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
