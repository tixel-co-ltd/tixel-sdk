use std::borrow::ToOwned;
use std::num::NonZeroUsize;
use std::string::String;

use tixel_firmware_protocol::gateway::TIXEL_UDP_PORT;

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

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct TransportOption {
    pub send_buffer_bytes: Option<NonZeroUsize>,
}
