use tixel_firmware_protocol::ErrorKind;

#[derive(Debug, Clone, thiserror::Error)]
#[non_exhaustive]
pub enum ResponseError {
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
