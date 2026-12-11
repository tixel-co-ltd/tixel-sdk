use alloc::string::String;

use thiserror::Error;

use crate::controller::InitError;

use tixel_rs_core::protocol::TIXEL_UDP_PORT;

#[derive(Debug, Clone, Error)]
#[non_exhaustive]
pub enum UdpError {
    #[error("network interface `{0}` not found")]
    InterfaceNotFound(String),

    #[error(
        "network interface `{0}` has no IPv6 link-local address; IPv6 is likely disabled on it"
    )]
    NoLinkLocalAddress(String),

    #[error(
        "no device responded on any interface; if a device is connected, check the host firewall: \
         the probe goes to ff02::1 but the reply comes from the device's own link-local address, \
         which stateful firewalls classify as an unsolicited inbound flow and drop. \
         Allow inbound UDP from source port {port} (e.g. \
         `ufw allow in on <iface> proto udp from fe80::/10 port {port}`)",
        port = TIXEL_UDP_PORT
    )]
    NoDeviceFound,

    #[error(
        "devices responded on multiple interfaces ({0}); specify one with TransportOption::iface"
    )]
    AmbiguousInterface(String),

    #[error("device discovery failed: {0}")]
    Discovery(InitError),

    #[error("geometry declares {expected} devices but {found} are attached")]
    DeviceCountMismatch { expected: usize, found: usize },

    #[error("socket error: {0}")]
    Io(String),
}

#[cfg(feature = "std")]
impl From<std::io::Error> for UdpError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(std::string::ToString::to_string(&e))
    }
}
