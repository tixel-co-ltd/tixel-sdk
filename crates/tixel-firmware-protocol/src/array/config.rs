use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned, little_endian::U32};

use crate::array::{DEFAULT_UART_BAUDRATE, UART_BAUDRATES};

const RX_FIFO_LEVEL_ONE_EIGHTH: u8 = 0b000;
const MAX_RX_FIFO_LEVEL: u8 = 0b100;

#[repr(C)]
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, FromBytes, Unaligned, IntoBytes, Immutable, KnownLayout,
)]
pub struct UartConfig {
    baudrate: U32,
    rx_fifo_level: u8,
}

impl UartConfig {
    pub fn new(baudrate: u32, rx_fifo_level: u8) -> Option<Self> {
        let config = Self {
            baudrate: baudrate.into(),
            rx_fifo_level,
        };
        config.is_valid().then_some(config)
    }

    pub fn is_valid(&self) -> bool {
        UART_BAUDRATES.contains(&self.baudrate()) && self.rx_fifo_level <= MAX_RX_FIFO_LEVEL
    }

    pub fn baudrate(&self) -> u32 {
        self.baudrate.get()
    }

    pub fn rx_fifo_level(&self) -> u8 {
        self.rx_fifo_level
    }
}

impl Default for UartConfig {
    fn default() -> Self {
        Self {
            baudrate: DEFAULT_UART_BAUDRATE.into(),
            rx_fifo_level: RX_FIFO_LEVEL_ONE_EIGHTH,
        }
    }
}
