use alloc::vec::Vec;

use tixel_rs_core::protocol::ErrorKind;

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
