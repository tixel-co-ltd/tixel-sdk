pub const NUM_BLOCKS_PER_LANE: usize = 5;
pub const TRANSDUCERS_PER_BLOCK: usize = 14;

pub const DEFAULT_UART_BAUDRATE: u32 = 2_500_000;
pub const UART_BAUDRATES: [u32; 6] = [
    DEFAULT_UART_BAUDRATE,
    3_000_000,
    3_750_000,
    4_500_000,
    5_000_000,
    5_625_000,
];

pub const PATTERN_MAX_SAMPLES: u16 = 1024;
pub const MOD_BUF_SIZE: usize = 4096;

pub const FIRMWARE_BUF_SIZE: usize = 4 * 1024;
