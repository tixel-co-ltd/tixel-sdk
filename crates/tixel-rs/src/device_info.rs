use core::fmt;

use tixel_protocol::GATEWAY_UID_LEN;
use tixel_rs_core::FirmwareVersion;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SerialNumber(pub [u8; GATEWAY_UID_LEN]);

impl fmt::Display for SerialNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|b| write!(f, "{b:02x}"))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeviceInfo {
    pub serial_number: SerialNumber,
    pub bootloader_version: Option<FirmwareVersion>,
}
