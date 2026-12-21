use pyo3::prelude::*;

fn new_error(class: &str, msg: String) -> PyErr {
    Python::attach(|py| {
        match py
            .import("tixel_core")
            .and_then(|m| m.getattr(class))
            .and_then(|c| c.call1((msg,)))
        {
            Ok(err) => PyErr::from_value(err),
            Err(err) => err,
        }
    })
}

pub fn generic<E: core::fmt::Display>(e: E) -> PyErr {
    new_error("TixelError", e.to_string())
}

pub fn invalid_argument<E: core::fmt::Display>(e: E) -> PyErr {
    new_error("InvalidArgumentError", e.to_string())
}

#[cfg(feature = "frame")]
#[allow(clippy::needless_pass_by_value)]
#[must_use]
pub fn client(e: tixel_rs::Error) -> PyErr {
    use tixel_rs::Error;
    let class = match &e {
        Error::DeviceError { .. }
        | Error::InvalidResponse
        | Error::FirmwareVersionMismatch { .. }
        | Error::Misaligned { .. } => "DeviceError",
        Error::Network(_) | Error::InvalidDeviceIndex(_) | Error::ConnectionClosed => {
            "NetworkError"
        }
        Error::InvalidPayload(_) => "InvalidArgumentError",
        Error::Timeout => "TimeoutError",
        _ => "TixelError",
    };
    new_error(class, e.to_string())
}
