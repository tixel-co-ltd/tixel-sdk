#![no_std]

pub mod array;
mod error_kind;
pub mod gateway;
pub mod params;
pub mod value;
pub mod version;

pub use error_kind::ErrorKind;
pub use version::FirmwareVersion;
