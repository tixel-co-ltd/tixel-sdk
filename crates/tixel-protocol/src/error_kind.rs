use num_enum::{FromPrimitive, IntoPrimitive};

#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[cfg_attr(any(feature = "impl-debug", test), derive(Debug))]
#[derive(Clone, Copy, PartialEq, Eq, FromPrimitive, IntoPrimitive)]
#[repr(u8)]
pub enum ErrorKind {
    NoError = 0x01,

    CrcMismatch = 0x10,
    InvalidPacketSize = 0x11,
    InvalidPacketAlignment = 0x12,
    InvalidBank = 0x14,
    InvalidSampleIndex = 0x15,
    InvalidDivider = 0x16,
    InvalidSize = 0x17,
    InvalidTransitionMode = 0x18,
    InvalidFociCount = 0x19,
    InvalidCoordShift = 0x1A,
    InvalidSoundSpeed = 0x1B,
    InvalidSilencerMode = 0x1C,
    InvalidSilencerValue = 0x1D,
    InvalidBufferOffset = 0x1E,
    InvalidDeviceId = 0x1F,
    NotInitialized = 0x20,
    TooManyDevices = 0x21,
    RealignTimeout = 0x22,
    FociNotConfigured = 0x23,
    InvalidPulseWidth = 0x25,
    InvalidDiagTarget = 0x26,
    InvalidSilencerSetting = 0x27,
    FirmwareUpdaterErrorFlash = 0x30,
    FirmwareUpdaterErrorSignature = 0x31,
    FirmwareUpdaterErrorBadState = 0x32,
    PhaseCorrectionStoreFailed = 0x33,
    PhaseCorrectionNotStored = 0x34,
    PhaseCorrectionVersionMismatch = 0x35,
    PhaseCorrectionCorrupted = 0x36,
    UnknownCommand = 0x7F,

    NotSupportedTag = 0x81,
    UartTimeout = 0x82,
    UartIo = 0x83,
    UartCobsDecode = 0x84,
    UartBufferOverflow = 0x85,
    UartCrcMismatch = 0x86,
    UartRetry = 0x87,
    SyncLost = 0x8C,
    InvalidSyncTime = 0x8D,
    Busy = 0x8E,
    InvalidDiagRequest = 0x8F,
    DownstreamStateNotVerified = 0x90,
    FailsafeConditionActive = 0x91,
    InvalidConfig = 0x92,

    #[num_enum(default)]
    Unknown = 0xFF,
}

#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[cfg_attr(any(feature = "impl-debug", test), derive(Debug))]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ErrorSource {
    None,
    Array,
    Gateway,
}

impl ErrorKind {
    pub const SOURCE_MASK: u8 = 0x80;

    pub const fn source(self) -> ErrorSource {
        match self {
            Self::NoError | Self::Unknown => ErrorSource::None,
            _ => {
                if (self as u8) & Self::SOURCE_MASK == 0 {
                    ErrorSource::Array
                } else {
                    ErrorSource::Gateway
                }
            }
        }
    }

    pub const fn is_array(self) -> bool {
        matches!(self.source(), ErrorSource::Array)
    }

    pub const fn is_gateway(self) -> bool {
        matches!(self.source(), ErrorSource::Gateway)
    }

    pub const fn is_uart_error(self) -> bool {
        matches!(
            self,
            Self::UartTimeout
                | Self::UartIo
                | Self::UartCobsDecode
                | Self::UartBufferOverflow
                | Self::UartCrcMismatch
                | Self::UartRetry
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_classification() {
        assert_eq!(ErrorKind::NoError.source(), ErrorSource::None);
        assert_eq!(ErrorKind::Unknown.source(), ErrorSource::None);
        assert_eq!(ErrorKind::CrcMismatch.source(), ErrorSource::Array);
        assert_eq!(ErrorKind::NotInitialized.source(), ErrorSource::Array);
        assert_eq!(ErrorKind::UnknownCommand.source(), ErrorSource::Array);
        assert_eq!(ErrorKind::NotSupportedTag.source(), ErrorSource::Gateway);
        assert_eq!(ErrorKind::Busy.source(), ErrorSource::Gateway);
        assert!(ErrorKind::CrcMismatch.is_array());
        assert!(ErrorKind::NotSupportedTag.is_gateway());
        assert!(!ErrorKind::NoError.is_array());
        assert!(!ErrorKind::NoError.is_gateway());
    }

    #[test]
    fn zero_is_unknown() {
        assert_eq!(ErrorKind::from(0x00u8), ErrorKind::Unknown);
    }

    #[test]
    fn round_trip_u8() {
        for k in [
            ErrorKind::NoError,
            ErrorKind::CrcMismatch,
            ErrorKind::InvalidPacketSize,
            ErrorKind::InvalidPacketAlignment,
            ErrorKind::InvalidBank,
            ErrorKind::InvalidSampleIndex,
            ErrorKind::InvalidDivider,
            ErrorKind::InvalidSize,
            ErrorKind::InvalidTransitionMode,
            ErrorKind::InvalidFociCount,
            ErrorKind::InvalidCoordShift,
            ErrorKind::InvalidSoundSpeed,
            ErrorKind::InvalidSilencerMode,
            ErrorKind::InvalidSilencerValue,
            ErrorKind::InvalidBufferOffset,
            ErrorKind::InvalidDeviceId,
            ErrorKind::NotInitialized,
            ErrorKind::TooManyDevices,
            ErrorKind::RealignTimeout,
            ErrorKind::FociNotConfigured,
            ErrorKind::InvalidPulseWidth,
            ErrorKind::InvalidDiagTarget,
            ErrorKind::InvalidSilencerSetting,
            ErrorKind::UnknownCommand,
            ErrorKind::FirmwareUpdaterErrorFlash,
            ErrorKind::FirmwareUpdaterErrorSignature,
            ErrorKind::FirmwareUpdaterErrorBadState,
            ErrorKind::NotSupportedTag,
            ErrorKind::UartTimeout,
            ErrorKind::UartIo,
            ErrorKind::UartCobsDecode,
            ErrorKind::UartBufferOverflow,
            ErrorKind::UartCrcMismatch,
            ErrorKind::UartRetry,
            ErrorKind::SyncLost,
            ErrorKind::InvalidSyncTime,
            ErrorKind::Busy,
            ErrorKind::InvalidDiagRequest,
            ErrorKind::DownstreamStateNotVerified,
            ErrorKind::FailsafeConditionActive,
            ErrorKind::InvalidConfig,
            ErrorKind::Unknown,
        ] {
            assert_eq!(ErrorKind::from(u8::from(k)), k);
        }
        assert_eq!(ErrorKind::from(0x40u8), ErrorKind::Unknown);
    }

    #[test]
    fn retired_invalid_parameter_code_is_unknown() {
        assert_eq!(ErrorKind::from(0x13u8), ErrorKind::Unknown);
    }

    #[test]
    fn error_kind_values_match_the_specification() {
        for (kind, value) in [
            (ErrorKind::NoError, 0x01),
            (ErrorKind::CrcMismatch, 0x10),
            (ErrorKind::InvalidPacketSize, 0x11),
            (ErrorKind::InvalidPacketAlignment, 0x12),
            (ErrorKind::InvalidBank, 0x14),
            (ErrorKind::InvalidSampleIndex, 0x15),
            (ErrorKind::InvalidDivider, 0x16),
            (ErrorKind::InvalidSize, 0x17),
            (ErrorKind::InvalidTransitionMode, 0x18),
            (ErrorKind::InvalidFociCount, 0x19),
            (ErrorKind::InvalidCoordShift, 0x1A),
            (ErrorKind::InvalidSoundSpeed, 0x1B),
            (ErrorKind::InvalidSilencerMode, 0x1C),
            (ErrorKind::InvalidSilencerValue, 0x1D),
            (ErrorKind::InvalidBufferOffset, 0x1E),
            (ErrorKind::NotInitialized, 0x20),
            (ErrorKind::TooManyDevices, 0x21),
            (ErrorKind::RealignTimeout, 0x22),
            (ErrorKind::FociNotConfigured, 0x23),
            (ErrorKind::InvalidSilencerSetting, 0x27),
            (ErrorKind::FirmwareUpdaterErrorFlash, 0x30),
            (ErrorKind::FirmwareUpdaterErrorSignature, 0x31),
            (ErrorKind::FirmwareUpdaterErrorBadState, 0x32),
            (ErrorKind::UnknownCommand, 0x7F),
            (ErrorKind::NotSupportedTag, 0x81),
            (ErrorKind::UartTimeout, 0x82),
            (ErrorKind::UartIo, 0x83),
            (ErrorKind::UartCobsDecode, 0x84),
            (ErrorKind::UartBufferOverflow, 0x85),
            (ErrorKind::UartCrcMismatch, 0x86),
            (ErrorKind::UartRetry, 0x87),
            (ErrorKind::SyncLost, 0x8C),
            (ErrorKind::InvalidSyncTime, 0x8D),
            (ErrorKind::Busy, 0x8E),
            (ErrorKind::InvalidDiagRequest, 0x8F),
            (ErrorKind::DownstreamStateNotVerified, 0x90),
            (ErrorKind::FailsafeConditionActive, 0x91),
            (ErrorKind::InvalidConfig, 0x92),
            (ErrorKind::Unknown, 0xFF),
        ] {
            assert_eq!(u8::from(kind), value);
            assert_eq!(ErrorKind::from(value), kind);
        }
    }
}
