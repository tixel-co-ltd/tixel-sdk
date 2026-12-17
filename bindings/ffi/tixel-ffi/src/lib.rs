mod client;
mod command;
mod firmware;
mod logging;
mod op;
mod reply;
mod udp;

use tixel_ffi_abi::{
    TIXEL_ERR, TIXEL_ERR_DEVICE, TIXEL_ERR_INVALID_ARGUMENT, TIXEL_ERR_NETWORK, TIXEL_ERR_TIMEOUT,
};
use tixel_rs::Error;

pub(crate) fn error_code(e: &Error) -> i32 {
    match e {
        Error::DeviceError { .. }
        | Error::InvalidResponse
        | Error::FirmwareVersionMismatch { .. }
        | Error::Misaligned { .. } => TIXEL_ERR_DEVICE,
        Error::Network(_) | Error::ConnectionClosed => TIXEL_ERR_NETWORK,
        Error::Timeout => TIXEL_ERR_TIMEOUT,
        Error::InvalidPayload(_) | Error::InvalidDeviceIndex(_) => TIXEL_ERR_INVALID_ARGUMENT,
        _ => TIXEL_ERR,
    }
}

tixel_ffi_abi::export_abi_version!();

#[cfg(test)]
mod tests;
