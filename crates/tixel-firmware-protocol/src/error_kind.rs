use num_enum::{FromPrimitive, IntoPrimitive};

#[derive(Clone, Copy, PartialEq, Eq, FromPrimitive, IntoPrimitive)]
#[cfg_attr(any(feature = "impl-debug", test), derive(Debug))]
#[repr(u8)]
pub enum ErrorKind {
    NoError = 0x01,

    CrcMismatch = 0x10,
    InvalidPacketSize = 0x11,
    InvalidPacketAlignment = 0x12,
    InvalidBank = 0x14,
    InvalidSampleIndex = 0x15,
    InvalidTransitionMode = 0x18,
    InvalidBufferOffset = 0x1E,
    InvalidBufferLength = 0x1F,

    NotInitialized = 0x20,
    TooManyBlocks = 0x21,
    InvalidConfig = 0x22,
    RealignTimeout = 0x23,
    FociNotConfigured = 0x24,

    FirmwareUpdaterErrorFlash = 0x30,
    FirmwareUpdaterErrorSignature = 0x31,
    FirmwareUpdaterErrorBadState = 0x32,
    PhaseCorrectionNotStored = 0x34,

    UnknownCommand = 0x7F,

    NotSupportedTag = 0x81,
    UartTimeout = 0x82,
    UartIo = 0x83,
    UartCobsDecode = 0x84,
    UartBufferOverflow = 0x85,
    UartCrcMismatch = 0x86,
    UartRetry = 0x87,
    SyncLost = 0x8C,
    DownstreamStateNotVerified = 0x90,

    #[num_enum(default)]
    Unknown = 0xFF,
}

impl ErrorKind {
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
