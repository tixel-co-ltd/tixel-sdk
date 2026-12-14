use core::{net::Ipv6Addr, time::Duration};

pub const TIXEL_UDP_PORT: u16 = 34997;

pub const ALL_NODES: Ipv6Addr = Ipv6Addr::new(0xff02, 0, 0, 0, 0, 0, 0, 1);

pub const MAX_PAYLOAD_SIZE: usize = 1443;

pub const ARRAY_PIPELINE_WINDOW: usize = 4;

pub const LANES_PER_UNIT: usize = 4;

pub const NUM_BLOCKS_PER_LANE: usize = 5;

pub const TRANSDUCERS_PER_BLOCK: usize = 14;

pub const TRANSDUCERS_PER_LANE: usize = NUM_BLOCKS_PER_LANE * TRANSDUCERS_PER_BLOCK;

pub const MOD_BUF_SIZE: usize = 4096;

pub const ULTRASOUND_FREQ_HZ: u32 = 40_000;

pub const ULTRASOUND_PERIOD: Duration =
    Duration::from_nanos(1_000_000_000 / ULTRASOUND_FREQ_HZ as u64);
