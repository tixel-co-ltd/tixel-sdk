use num_enum::{FromPrimitive, IntoPrimitive};

#[derive(Debug, Clone, Copy, PartialEq, Eq, FromPrimitive, IntoPrimitive)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[repr(u8)]
pub enum Tag {
    Discover = 0x01,
    AssignId = 0x02,
    UnblockDownstream = 0x03,
    EnableSync = 0x04,
    ReadUnitInfo = 0x05,
    ResetId = 0x06,
    ReadSyncStatus = 0x09,
    EnableSyncAt = 0x0A,
    ReadDeviceInfo = 0x0B,
    Synchronize = 0x0C,
    GatewayWriteFirmwareBuf = 0x10,
    GatewayCheckFirmwareBuf = 0x11,
    GatewayFlashFirmware = 0x12,
    GatewayUpdateFirmware = 0x13,
    GatewayCommitFirmwareUpdate = 0x14,
    GatewayReadLastFault = 0x15,
    GatewayResetArray = 0x16,
    GatewayReboot = 0x18,
    ReleaseFailsafe = 0x19,
    GatewaySetConfig = 0x1A,
    GatewayReadConfig = 0x1B,
    ReadFirmwareVersion = 0x30,
    InternalDiag = 0x31,

    ArrayReadFirmwareVersion = 0x80,
    ArrayEcho = 0x81,
    ArrayHeartbeat = 0x82,
    ArrayWriteFirmwareBuf = 0x83,
    ArrayCheckFirmwareBuf = 0x84,
    ArrayFlashFirmware = 0x85,
    ArrayUpdateFirmware = 0x86,
    ArrayCommitFirmwareUpdate = 0x87,
    ArrayInit = 0x88,
    ArrayWritePatternPhase = 0x89,
    ArrayWriteModulationBuf = 0x8A,
    ArrayConfigModulation = 0x8B,
    ArrayConfigSilencer = 0x8C,
    ArrayReadLastFault = 0x8D,
    ArrayRealign = 0x8E,
    ArrayReadSyncDiag = 0x8F,
    ArrayWritePatternIntensity = 0x90,
    ArrayConfigPattern = 0x91,
    ArrayChangePatternBank = 0x92,
    ArrayConfigFociPattern = 0x93,
    ArrayConfigFociTransducers = 0x94,
    ArrayWritePatternFoci = 0x95,
    ArrayWritePulseWidthBuf = 0x96,
    ArrayWriteOutputMask = 0x97,
    ArrayWritePatternPacked = 0x98,
    ArrayReadRelayDiag = 0x99,
    ArrayClear = 0x9A,
    ArrayClearDiag = 0x9B,
    ArrayWritePhaseCorrection = 0x9C,
    ArrayStorePhaseCorrection = 0x9D,
    ArrayReadPhaseCorrection = 0x9E,
    ArrayRestorePhaseCorrection = 0x9F,
    ArrayChangeModulationBank = 0xA0,
    ArrayWritePatternFused = 0xA1,
    ArrayReadDeviceInfo = 0xA2,

    Echo = 0xF0,

    #[num_enum(default)]
    Unknown = 0xFF,
}

impl Tag {
    #[must_use]
    pub const fn is_array_forward(self) -> bool {
        matches!(self as u8, 0x80..=0xBF)
    }

    #[must_use]
    pub const fn is_exclusive(self) -> bool {
        matches!(
            self,
            Self::ArrayInit
                | Self::ArrayUpdateFirmware
                | Self::ArrayRealign
                | Self::GatewayResetArray
                | Self::ReleaseFailsafe
                | Self::GatewaySetConfig
                | Self::Synchronize
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn array_forward_tags_lie_in_the_uart_relay_range() {
        assert!(Tag::ArrayWritePatternPhase.is_array_forward());
        assert!(Tag::ArrayReadSyncDiag.is_array_forward());
        assert!(Tag::ArrayChangePatternBank.is_array_forward());
        assert!(Tag::ArrayWritePatternFoci.is_array_forward());
        assert!(Tag::ArrayWritePulseWidthBuf.is_array_forward());
        assert!(Tag::ArrayWriteOutputMask.is_array_forward());
        assert!(Tag::ArrayWritePatternPacked.is_array_forward());
        assert!(Tag::ArrayReadRelayDiag.is_array_forward());
        assert!(Tag::ArrayClear.is_array_forward());
        assert!(Tag::ArrayClearDiag.is_array_forward());
        assert!(Tag::ArrayWritePhaseCorrection.is_array_forward());
        assert!(Tag::ArrayStorePhaseCorrection.is_array_forward());
        assert!(Tag::ArrayReadPhaseCorrection.is_array_forward());
        assert!(Tag::ArrayRestorePhaseCorrection.is_array_forward());
        assert!(Tag::ArrayChangeModulationBank.is_array_forward());
        assert!(Tag::ArrayWritePatternFused.is_array_forward());
        assert!(Tag::ArrayReadDeviceInfo.is_array_forward());
        assert!(!Tag::ReadDeviceInfo.is_array_forward());
        assert!(!Tag::Synchronize.is_array_forward());
        assert!(!Tag::Echo.is_array_forward());
        assert!(!Tag::ReadFirmwareVersion.is_array_forward());
        assert!(!Tag::InternalDiag.is_array_forward());
        assert!(!Tag::GatewayUpdateFirmware.is_array_forward());
        assert!(!Tag::GatewayReboot.is_array_forward());
        assert!(!Tag::ReleaseFailsafe.is_array_forward());
        assert!(!Tag::GatewaySetConfig.is_array_forward());
        assert!(!Tag::GatewayReadConfig.is_array_forward());
        assert!(!Tag::Unknown.is_array_forward());
    }

    #[test]
    fn only_commands_the_gateway_runs_exclusively_are_exclusive() {
        assert!(Tag::ArrayInit.is_exclusive());
        assert!(Tag::ArrayUpdateFirmware.is_exclusive());
        assert!(Tag::ArrayRealign.is_exclusive());
        assert!(Tag::GatewayResetArray.is_exclusive());
        assert!(Tag::ReleaseFailsafe.is_exclusive());
        assert!(Tag::GatewaySetConfig.is_exclusive());
        assert!(Tag::Synchronize.is_exclusive());
        assert!(!Tag::ArrayWritePatternPhase.is_exclusive());
        assert!(!Tag::ArrayHeartbeat.is_exclusive());
        assert!(!Tag::GatewayReadConfig.is_exclusive());
        assert!(!Tag::ReadFirmwareVersion.is_exclusive());
    }

    #[test]
    fn unassigned_values_are_unknown() {
        assert_eq!(Tag::from(0x40), Tag::Unknown);
    }

    #[test]
    fn tag_values_match_the_specification() {
        for (tag, value) in [
            (Tag::Discover, 0x01),
            (Tag::AssignId, 0x02),
            (Tag::UnblockDownstream, 0x03),
            (Tag::EnableSync, 0x04),
            (Tag::ReadUnitInfo, 0x05),
            (Tag::ResetId, 0x06),
            (Tag::ReadSyncStatus, 0x09),
            (Tag::EnableSyncAt, 0x0A),
            (Tag::ReadDeviceInfo, 0x0B),
            (Tag::GatewayWriteFirmwareBuf, 0x10),
            (Tag::GatewayCheckFirmwareBuf, 0x11),
            (Tag::GatewayFlashFirmware, 0x12),
            (Tag::GatewayUpdateFirmware, 0x13),
            (Tag::GatewayCommitFirmwareUpdate, 0x14),
            (Tag::GatewayReadLastFault, 0x15),
            (Tag::GatewayResetArray, 0x16),
            (Tag::GatewayReboot, 0x18),
            (Tag::ReleaseFailsafe, 0x19),
            (Tag::GatewaySetConfig, 0x1A),
            (Tag::GatewayReadConfig, 0x1B),
            (Tag::ReadFirmwareVersion, 0x30),
            (Tag::InternalDiag, 0x31),
            (Tag::ArrayReadFirmwareVersion, 0x80),
            (Tag::ArrayEcho, 0x81),
            (Tag::ArrayHeartbeat, 0x82),
            (Tag::ArrayWriteFirmwareBuf, 0x83),
            (Tag::ArrayCheckFirmwareBuf, 0x84),
            (Tag::ArrayFlashFirmware, 0x85),
            (Tag::ArrayUpdateFirmware, 0x86),
            (Tag::ArrayCommitFirmwareUpdate, 0x87),
            (Tag::ArrayInit, 0x88),
            (Tag::ArrayWritePatternPhase, 0x89),
            (Tag::ArrayWritePatternIntensity, 0x90),
            (Tag::ArrayConfigPattern, 0x91),
            (Tag::ArrayChangePatternBank, 0x92),
            (Tag::ArrayConfigFociPattern, 0x93),
            (Tag::ArrayConfigFociTransducers, 0x94),
            (Tag::ArrayWritePatternFoci, 0x95),
            (Tag::ArrayWriteModulationBuf, 0x8A),
            (Tag::ArrayConfigModulation, 0x8B),
            (Tag::ArrayConfigSilencer, 0x8C),
            (Tag::ArrayReadLastFault, 0x8D),
            (Tag::ArrayRealign, 0x8E),
            (Tag::ArrayReadSyncDiag, 0x8F),
            (Tag::ArrayWritePulseWidthBuf, 0x96),
            (Tag::ArrayWriteOutputMask, 0x97),
            (Tag::ArrayWritePatternPacked, 0x98),
            (Tag::ArrayReadRelayDiag, 0x99),
            (Tag::ArrayClear, 0x9A),
            (Tag::ArrayClearDiag, 0x9B),
            (Tag::ArrayWritePhaseCorrection, 0x9C),
            (Tag::ArrayStorePhaseCorrection, 0x9D),
            (Tag::ArrayReadPhaseCorrection, 0x9E),
            (Tag::ArrayRestorePhaseCorrection, 0x9F),
            (Tag::ArrayChangeModulationBank, 0xA0),
            (Tag::ArrayWritePatternFused, 0xA1),
            (Tag::ArrayReadDeviceInfo, 0xA2),
            (Tag::Echo, 0xF0),
            (Tag::Unknown, 0xFF),
        ] {
            assert_eq!(u8::from(tag), value);
            assert_eq!(Tag::from(value), tag);
        }
    }
}
