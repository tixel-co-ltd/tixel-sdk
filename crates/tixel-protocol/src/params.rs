use core::net::Ipv6Addr;

pub const TIXEL_UDP_PORT: u16 = 34997;

pub const ALL_NODES: Ipv6Addr = Ipv6Addr::new(0xff02, 0, 0, 0, 0, 0, 0, 1);

pub const MAX_PAYLOAD_SIZE: usize = 1443;

pub const ARRAY_PIPELINE_WINDOW: usize = 4;

pub const LANES_PER_UNIT: usize = 4;

pub const NUM_DEVICES_PER_LANE: usize = 5;

pub const TRANSDUCERS_PER_DEVICE: usize = 14;

pub const TRANSDUCERS_PER_LANE: usize = NUM_DEVICES_PER_LANE * TRANSDUCERS_PER_DEVICE;

pub const MOD_BUF_SIZE: usize = 4096;

pub const ULTRASOUND_FREQ_HZ: u32 = 40_000;
