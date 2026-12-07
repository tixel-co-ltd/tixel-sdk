use alloc::vec::Vec;

use tixel_rs_core::protocol::ErrorKind;

#[derive(Debug, Clone, thiserror::Error)]
#[non_exhaustive]
pub enum HalError {
    #[error("Invalid response")]
    InvalidResponse,
    #[error("Remote error: {0:?}")]
    RemoteError(ErrorKind),
    #[error("Remote UART error: {kind:?} (lanes: {lane_diag:?})")]
    RemoteUartError {
        kind: ErrorKind,
        lane_diag: Vec<ErrorKind>,
    },
}
