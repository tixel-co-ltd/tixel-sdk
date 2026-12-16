use std::time::Duration;

use crate::instruction::HalError;
use crate::udp::UdpError;
use tixel_rs_core::params::{EMISSION_MAX_INDICES, MOD_BUFFER_SAMPLES, NUM_FOCI_MAX};
use tixel_rs_core::protocol::{ErrorKind as WireErrorKind, MAX_PAYLOAD_SIZE};

#[derive(Debug, Clone, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    #[error("device {device} returned {kind:?}")]
    #[non_exhaustive]
    DeviceError {
        device: usize,
        kind: ErrorKind,
        #[doc(hidden)]
        wire: WireErrorKind,
    },
    #[error("timed out waiting for response")]
    Timeout,
    #[error("the receiver task is not running")]
    ReceiverStopped,
    #[error("network error: {0}")]
    Network(#[from] UdpError),
    #[error("invalid payload: {0}")]
    InvalidPayload(#[from] PayloadError),
    #[error("invalid response")]
    InvalidResponse,
    #[error("device {0} does not exist")]
    InvalidDeviceIndex(usize),
    #[error(
        "device {device} runs an inconsistent firmware set; reinstall the firmware with tixel-firmware-updater"
    )]
    FirmwareVersionMismatch { device: usize },
    #[error(
        "device {device} started its output out of step with the others; send Synchronize again"
    )]
    Misaligned { device: usize },
}

impl Error {
    pub(crate) fn device(device: usize, kind: WireErrorKind) -> Self {
        tracing::debug!("device {device} reported {kind:?}");
        Self::DeviceError {
            device,
            kind: ErrorKind::from_wire(kind),
            wire: kind,
        }
    }
}

pub(crate) fn convert_hal(device: usize, e: HalError) -> Error {
    match e {
        HalError::RemoteError(kind) => Error::device(device, kind),
        HalError::RemoteUartError { kind, lane_diag } => {
            tracing::debug!("device {device} per-lane status: {lane_diag:?}");
            Error::device(device, kind)
        }
        HalError::InvalidResponse => Error::InvalidResponse,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ErrorKind {
    InvalidRequest,
    InvalidBank,
    InvalidSampleIndex,
    InvalidDivider,
    InvalidSize,
    InvalidTransitionMode,
    InvalidFociCount,
    InvalidCoordShift,
    InvalidSoundSpeed,
    InvalidSilencerMode,
    InvalidSilencerValue,
    InvalidSilencerSetting,
    InvalidBufferOffset,
    InvalidPulseWidth,
    InvalidSyncTime,
    InvalidConfig,
    NotInitialized,
    FociNotConfigured,
    PhaseCorrectionStoreFailed,
    PhaseCorrectionNotStored,
    PhaseCorrectionVersionMismatch,
    PhaseCorrectionCorrupted,
    FirmwareUpdateFailed,
    Unsupported,
    SyncLost,
    Busy,
    FailsafeConditionActive,
    InternalFault,
    Unknown,
}

impl ErrorKind {
    pub(crate) fn from_wire(kind: WireErrorKind) -> Self {
        match kind {
            WireErrorKind::InvalidBlockId
            | WireErrorKind::TooManyBlocks
            | WireErrorKind::InvalidDiagTarget
            | WireErrorKind::InvalidDiagRequest => Self::InvalidRequest,
            WireErrorKind::InvalidBank => Self::InvalidBank,
            WireErrorKind::InvalidSampleIndex => Self::InvalidSampleIndex,
            WireErrorKind::InvalidDivider => Self::InvalidDivider,
            WireErrorKind::InvalidSize => Self::InvalidSize,
            WireErrorKind::InvalidTransitionMode => Self::InvalidTransitionMode,
            WireErrorKind::InvalidFociCount => Self::InvalidFociCount,
            WireErrorKind::InvalidCoordShift => Self::InvalidCoordShift,
            WireErrorKind::InvalidSoundSpeed => Self::InvalidSoundSpeed,
            WireErrorKind::InvalidSilencerMode => Self::InvalidSilencerMode,
            WireErrorKind::InvalidSilencerValue => Self::InvalidSilencerValue,
            WireErrorKind::InvalidSilencerSetting => Self::InvalidSilencerSetting,
            WireErrorKind::InvalidBufferOffset => Self::InvalidBufferOffset,
            WireErrorKind::InvalidPulseWidth => Self::InvalidPulseWidth,
            WireErrorKind::InvalidSyncTime => Self::InvalidSyncTime,
            WireErrorKind::InvalidConfig => Self::InvalidConfig,
            WireErrorKind::NotInitialized => Self::NotInitialized,
            WireErrorKind::FociNotConfigured => Self::FociNotConfigured,
            WireErrorKind::PhaseCorrectionStoreFailed => Self::PhaseCorrectionStoreFailed,
            WireErrorKind::PhaseCorrectionNotStored => Self::PhaseCorrectionNotStored,
            WireErrorKind::PhaseCorrectionVersionMismatch => Self::PhaseCorrectionVersionMismatch,
            WireErrorKind::PhaseCorrectionCorrupted => Self::PhaseCorrectionCorrupted,
            WireErrorKind::FirmwareUpdaterErrorFlash
            | WireErrorKind::FirmwareUpdaterErrorSignature
            | WireErrorKind::FirmwareUpdaterErrorBadState => Self::FirmwareUpdateFailed,
            WireErrorKind::UnknownCommand | WireErrorKind::NotSupportedTag => Self::Unsupported,
            WireErrorKind::SyncLost => Self::SyncLost,
            WireErrorKind::Busy => Self::Busy,
            WireErrorKind::FailsafeConditionActive => Self::FailsafeConditionActive,
            WireErrorKind::CrcMismatch
            | WireErrorKind::InvalidPacketSize
            | WireErrorKind::InvalidPacketAlignment
            | WireErrorKind::UartTimeout
            | WireErrorKind::UartIo
            | WireErrorKind::UartCobsDecode
            | WireErrorKind::UartBufferOverflow
            | WireErrorKind::UartCrcMismatch
            | WireErrorKind::UartRetry
            | WireErrorKind::RealignTimeout
            | WireErrorKind::DownstreamStateNotVerified => Self::InternalFault,
            WireErrorKind::NoError | WireErrorKind::Unknown => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum PayloadError {
    #[error("geometry has no device")]
    EmptyGeometry,
    #[error("per-device data has {len} entr(ies) but device {device} was requested")]
    DeviceDataOutOfRange { device: usize, len: usize },
    #[error("device {device} has {got} transducer entr(ies) but {expected} are required")]
    TransducerCountMismatch {
        device: usize,
        got: usize,
        expected: usize,
    },
    #[error(
        "device {device} has {num_transducers} transducers; drive mapping requires the Tixel layout"
    )]
    UnsupportedDeviceLayout {
        device: usize,
        num_transducers: usize,
    },
    #[error("modulation data must not be empty")]
    ModulationDataEmpty,
    #[error("modulation size {size} is out of range 1..={max}", max = MOD_BUFFER_SAMPLES)]
    ModulationSizeOutOfRange { size: usize },
    #[error("pattern index {index} is past the last sample")]
    PatternIndexOutOfRange { index: u16 },
    #[error("pattern size {size} is out of range 1..={max}", max = EMISSION_MAX_INDICES)]
    PatternSizeOutOfRange { size: usize },
    #[error("pattern STM has {phases} phase samples but {intensities} intensity samples")]
    PatternStmLengthMismatch { phases: usize, intensities: usize },
    #[error(
        "strict silencer {axis} completion of {completion_steps} steps exceeds the pattern divider {divider}"
    )]
    SilencerConstraint {
        axis: SilencerAxis,
        completion_steps: u16,
        divider: u16,
    },
    #[error(
        "strict silencer intensity completion of {completion_steps} steps exceeds the modulation divider {divider}"
    )]
    SilencerModulationConstraint { completion_steps: u16, divider: u16 },
    #[error("silencer completion time {0:?} is not a multiple of the 25 us ultrasound period")]
    SilencerCompletionTimeNotMultiple(Duration),
    #[error("silencer completion time {0:?} is out of range 25 us..=65535 x 25 us")]
    SilencerCompletionTimeOutOfRange(Duration),
    #[error("foci must not be empty")]
    FociEmpty,
    #[error("number of foci per sample must be 1..={max}, got {num_foci}", max = NUM_FOCI_MAX)]
    NumFociOutOfRange { num_foci: usize },
    #[error("sample {index} has {got} foci but sample 0 has {expected}")]
    NumFociMismatch {
        index: usize,
        expected: usize,
        got: usize,
    },
    #[error("coord_shift {coord_shift} is out of range 0..=2")]
    FociCoordShiftOutOfRange { coord_shift: u8 },
    #[error("coordinate {mm} mm is outside the +-3276.775 mm the wire format can carry")]
    FociCoordOutOfRange { mm: f32 },
    #[error(
        "focus geometry spans {max_axis_delta_mm} mm on one axis; the largest supported span is 3784 mm"
    )]
    FociOutOfRange { max_axis_delta_mm: u32 },
    #[doc(hidden)]
    #[error("block id {block_id} does not exist")]
    FociBlockIdOutOfRange { block_id: u8 },
    #[error("sound speed {mm_per_s} mm/s cannot be represented on the wire")]
    SoundSpeedOutOfRange { mm_per_s: f32 },
    #[error("payload of {len} bytes exceeds the {max}-byte limit of one datagram", max = MAX_PAYLOAD_SIZE)]
    PayloadTooLarge { len: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SilencerAxis {
    Phase,
    Intensity,
}

impl std::fmt::Display for SilencerAxis {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Phase => f.write_str("phase"),
            Self::Intensity => f.write_str("intensity"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_wire_kind_folds_into_a_user_kind_without_developer_vocabulary() {
        for code in 0..=u8::MAX {
            let wire = WireErrorKind::from(code);
            let kind = ErrorKind::from_wire(wire);
            let name = std::format!("{kind:?}");
            assert!(
                ![
                    "Uart",
                    "Realign",
                    "Block",
                    "Array",
                    "Gateway",
                    "Downstream",
                    "Diag"
                ]
                .iter()
                .any(|w| name.contains(w)),
                "{name}"
            );
        }
    }

    #[test]
    fn internal_link_failures_fold_into_internal_fault() {
        for wire in [
            WireErrorKind::UartTimeout,
            WireErrorKind::UartIo,
            WireErrorKind::UartCobsDecode,
            WireErrorKind::UartBufferOverflow,
            WireErrorKind::UartCrcMismatch,
            WireErrorKind::UartRetry,
            WireErrorKind::RealignTimeout,
            WireErrorKind::DownstreamStateNotVerified,
        ] {
            assert_eq!(ErrorKind::from_wire(wire), ErrorKind::InternalFault);
        }
        assert_eq!(
            ErrorKind::from_wire(WireErrorKind::InvalidBlockId),
            ErrorKind::InvalidRequest
        );
        assert_eq!(ErrorKind::from_wire(WireErrorKind::Busy), ErrorKind::Busy);
    }

    #[test]
    fn a_device_error_keeps_the_wire_kind_for_diagnostics() {
        let Error::DeviceError { device, kind, wire } =
            Error::device(3, WireErrorKind::UartTimeout)
        else {
            panic!("expected DeviceError");
        };
        assert_eq!((device, kind), (3, ErrorKind::InternalFault));
        assert!(wire == WireErrorKind::UartTimeout);
    }
}
