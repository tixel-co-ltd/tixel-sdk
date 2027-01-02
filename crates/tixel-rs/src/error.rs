use tixel_firmware_protocol::ErrorKind;

use crate::command::ResponseError;
use crate::udp::NetworkError;

#[derive(Debug, Clone, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    #[error("device {device} returned {kind:?}")]
    #[non_exhaustive]
    DeviceError { device: usize, kind: ErrorKind },
    #[error("timed out waiting for response")]
    Timeout,
    #[error("the connection task is not running")]
    ConnectionClosed,
    #[error("network error: {0}")]
    Network(#[from] NetworkError),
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
    pub(crate) fn device(device: usize, kind: ErrorKind) -> Self {
        tracing::debug!("device {device} reported {kind:?}");
        Self::DeviceError { device, kind }
    }

    pub(crate) fn from_response(device: usize, e: ResponseError) -> Self {
        match e {
            ResponseError::RemoteError(kind) => Self::device(device, kind),
            ResponseError::RemoteUartError { kind, lane_diag } => {
                tracing::debug!("device {device} per-lane status: {lane_diag:?}");
                Self::device(device, kind)
            }
            ResponseError::InvalidResponse => Self::InvalidResponse,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum PayloadError {
    #[error("geometry has no device")]
    EmptyGeometry,
    #[error("the data covers {got} devices but the geometry has {expected}")]
    DeviceCountMismatch { expected: usize, got: usize },
    #[error("the data for device {device} covers {got} transducers but the device has {expected}")]
    TransducerCountMismatch {
        device: usize,
        expected: usize,
        got: usize,
    },
    #[error("{len} samples at offset {offset} do not fit in 1..={max} samples")]
    SamplesOutOfRange {
        offset: usize,
        len: usize,
        max: usize,
    },
    #[error("the STM has {phases} phase samples but {intensities} intensity samples")]
    StmLengthMismatch { phases: usize, intensities: usize },
    #[error("the number of foci per sample must be 1..=8, got {num_foci}")]
    NumFociOutOfRange { num_foci: usize },
    #[error("sample {index} has {got} foci but sample 0 has {expected}")]
    NumFociMismatch {
        index: usize,
        expected: usize,
        got: usize,
    },
    #[error("coord_shift {coord_shift} is out of range 0..=2")]
    CoordShiftOutOfRange { coord_shift: u8 },
    #[error("the coordinate {mm} mm is out of range -3276.775..=3276.775 mm")]
    CoordOutOfRange { mm: f32 },
    #[error("a focus is {mm} mm away from a transducer along one axis; the limit is 3783.7 mm")]
    FociTooFar { mm: f32 },
    #[error("the sound speed {m_per_s} m/s is out of range")]
    SoundSpeedOutOfRange { m_per_s: f32 },
}
