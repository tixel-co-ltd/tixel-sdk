use core::net::Ipv6Addr;

pub const TIXEL_UDP_PORT: u16 = 34997;

pub const ALL_NODES: Ipv6Addr = Ipv6Addr::new(0xff02, 0, 0, 0, 0, 0, 0, 1);

pub const MAX_PAYLOAD_SIZE: usize = 1443;

pub const LANES: usize = 4;

pub const DOWNSTREAM_LINK_FLAG: u8 = 0b01;
pub const DOWNSTREAM_BLOCKED_FLAG: u8 = 0b10;

pub const FIRMWARE_BUF_SIZE: usize = 4 * 1024;
