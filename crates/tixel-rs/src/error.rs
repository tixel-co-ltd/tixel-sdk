use alloc::vec::Vec;
use core::time::Duration;

use crate::instruction::HalError;
use crate::instruction::SyncState;
use crate::udp::UdpError;
use tixel_rs_core::params::{EMISSION_MAX_INDICES, MOD_BUFFER_SAMPLES, NUM_FOCI_MAX};
use tixel_rs_core::protocol::{ErrorKind, MAX_PAYLOAD_SIZE};

#[derive(Debug, Clone, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    #[error("device {device} returned {kind:?}")]
    DeviceError { device: usize, kind: ErrorKind },
    #[error("UART transport error on device {device}: {kind:?} (lanes: {lane_diag:?})")]
    UartError {
        device: usize,
        kind: ErrorKind,
        lane_diag: Vec<ErrorKind>,
    },
    #[error("timed out waiting for response")]
    Timeout,
    #[error("network error: {0}")]
    Network(#[from] UdpError),
    #[error("invalid payload: {0}")]
    InvalidPayload(#[from] PayloadError),
    #[error("invalid response")]
    InvalidResponse,
    #[error("unit {0} does not exist")]
    InvalidUnitIndex(usize),
    #[error("realign could not align the units: {0}")]
    Realign(#[from] RealignError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum RealignError {
    #[error("unit {unit} is {state:?}; realign needs a servo locked to PPS")]
    NotLocked { unit: usize, state: SyncState },
    #[error("unit {unit} did not restart sync_u within the enable window")]
    EnableMissed { unit: usize },
    #[error("unit {unit} restarted sync_u {periods} carrier period(s) late")]
    Late { unit: usize, periods: u8 },
    #[error("units restarted sync_u on different PPS edges ({spread_ms} ms apart)")]
    EdgeSpread { spread_ms: u128 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SilencerAxis {
    Phase,
    Intensity,
}

impl core::fmt::Display for SilencerAxis {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Phase => f.write_str("phase"),
            Self::Intensity => f.write_str("intensity"),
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
    #[error("array module device id {device_id} does not exist")]
    FociDeviceIdOutOfRange { device_id: u8 },
    #[error("sound speed {mm_per_s} mm/s cannot be represented on the wire")]
    SoundSpeedOutOfRange { mm_per_s: f32 },
    #[error("payload of {len} bytes exceeds the {max}-byte limit of one datagram", max = MAX_PAYLOAD_SIZE)]
    PayloadTooLarge { len: usize },
}

pub(crate) fn convert_hal(device: usize, e: HalError) -> Error {
    match e {
        HalError::RemoteError(kind) => Error::DeviceError { device, kind },
        HalError::RemoteUartError { kind, lane_diag } => Error::UartError {
            device,
            kind,
            lane_diag,
        },
        HalError::InvalidResponse => Error::InvalidResponse,
    }
}
