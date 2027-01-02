use std::string::String;

use thiserror::Error;
use tixel_firmware_protocol::gateway::TIXEL_UDP_PORT;

use crate::controller::DiscoveryError;

#[derive(Debug, Clone, Error)]
#[non_exhaustive]
pub enum NetworkError {
    #[error("network interface `{0}` not found")]
    InterfaceNotFound(String),

    #[error("network interface `{0}` has no IPv6 link-local address")]
    NoLinkLocalAddress(String),

    #[error(
        "no device responded on any interface. Allow inbound UDP from source port {}",
        TIXEL_UDP_PORT
    )]
    NoDeviceFound,

    #[error(
        "devices responded on multiple interfaces ({0}); specify one with TransportOption::iface"
    )]
    AmbiguousInterface(String),

    #[error("device discovery failed: {0}")]
    Discovery(DiscoveryError),

    #[error("geometry declares {expected} devices but {found} are found")]
    DeviceCountMismatch { expected: usize, found: usize },

    #[error("socket error: {0}")]
    Io(String),
}

impl From<std::io::Error> for NetworkError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(std::string::ToString::to_string(&e))
    }
}
