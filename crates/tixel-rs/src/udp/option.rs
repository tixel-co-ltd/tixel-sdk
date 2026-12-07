use alloc::borrow::ToOwned;
use alloc::string::String;
use core::time::Duration;

use tixel_rs_core::protocol::TIXEL_UDP_PORT;

pub const DEFAULT_MAX_INFLIGHT: usize = 4;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Interface {
    #[default]
    Auto,
    Name(String),
    Loopback(u16),
}

const LOOPBACK: &str = "loopback";

impl From<String> for Interface {
    fn from(name: String) -> Self {
        Self::from(name.as_str())
    }
}

impl From<&str> for Interface {
    fn from(name: &str) -> Self {
        match name.strip_prefix(LOOPBACK) {
            Some("") => Self::Loopback(TIXEL_UDP_PORT),
            Some(port) => match port.strip_prefix(':').and_then(|port| port.parse().ok()) {
                Some(port) => Self::Loopback(port),
                None => Self::Name(name.to_owned()),
            },
            None => Self::Name(name.to_owned()),
        }
    }
}

impl<T: Into<Interface>> From<Option<T>> for Interface {
    fn from(name: Option<T>) -> Self {
        name.map_or(Self::Auto, Into::into)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransportOption {
    pub iface: Interface,
    pub timeout: Duration,
    pub open_timeout: Duration,
    pub realign_timeout: Duration,
    pub realign_attempts: usize,
    pub max_inflight: usize,
    pub init_arrays_on_open: bool,
}

impl Default for TransportOption {
    fn default() -> Self {
        Self {
            iface: Interface::Auto,
            timeout: Duration::from_millis(500),
            open_timeout: Duration::from_secs(30),
            realign_timeout: Duration::from_secs(2),
            realign_attempts: 3,
            max_inflight: DEFAULT_MAX_INFLIGHT,
            init_arrays_on_open: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loopback_name_selects_the_emulator() {
        assert_eq!(
            Interface::from("loopback"),
            Interface::Loopback(TIXEL_UDP_PORT)
        );
        assert_eq!(
            Interface::from("loopback:40000"),
            Interface::Loopback(40000)
        );
        assert_eq!(
            Interface::from("loopback:x"),
            Interface::Name("loopback:x".to_owned())
        );
        assert_eq!(Interface::from("eth0"), Interface::Name("eth0".to_owned()));
    }
}
