use tixel_firmware_protocol::{
    ErrorKind,
    array::{NUM_BLOCKS_PER_LANE, instruction::WriteModulationBuf},
    gateway::{LANES, TixelHeader, instruction::ArrayTransactHeader},
};

const GATEWAY_LINK_BPS: f64 = 100e6;
const CHAIN_LINK_BPS: f64 = 1e9;
const ETH_MIN_FRAME: usize = 64;
const ETH_FRAME_OVERHEAD: usize = 14 + 40 + 8 + size_of::<TixelHeader>() + 4;
const ETH_PREAMBLE_AND_GAP: usize = 8 + 12;

const UART_BITS_PER_BYTE: usize = 10;
const UART_FRAME_OVERHEAD: usize = 3 + 2;
const BLOCK_REPLY_HEADER: usize = 4;

pub struct Wire {
    pub payload_bytes: usize,
    pub latency_us: f64,
    pub interval_us: f64,
}

impl Wire {
    pub fn gateway(size: usize, devices: usize) -> Self {
        Self::new(size, size, size, devices, 0.0, 0.0)
    }

    pub fn array_echo(size: usize, devices: usize, baudrate: u32) -> Self {
        let blocks = LANES * NUM_BLOCKS_PER_LANE;
        let reply = BLOCK_REPLY_HEADER + size;
        Self::new(
            size * blocks,
            size_of::<ArrayTransactHeader>() + size * LANES,
            reply * blocks,
            devices,
            uart_us(size, baudrate),
            uart_us(reply, baudrate) * NUM_BLOCKS_PER_LANE as f64,
        )
    }

    pub fn array_write(size: usize, devices: usize, baudrate: u32) -> Self {
        let request = size_of::<WriteModulationBuf>();
        Self::new(
            size * LANES,
            size_of::<ArrayTransactHeader>() + request * LANES,
            BLOCK_REPLY_HEADER * LANES * NUM_BLOCKS_PER_LANE,
            devices,
            uart_us(request, baudrate),
            uart_us(size_of::<ErrorKind>(), baudrate) * NUM_BLOCKS_PER_LANE as f64,
        )
    }

    fn new(
        payload_bytes: usize,
        request: usize,
        reply: usize,
        devices: usize,
        uart_down_us: f64,
        uart_up_us: f64,
    ) -> Self {
        let down_us = eth_us(request, GATEWAY_LINK_BPS);
        let up_us = eth_us(reply, GATEWAY_LINK_BPS);
        let chain_up_us = eth_us(reply, CHAIN_LINK_BPS) * devices as f64;
        Self {
            payload_bytes,
            latency_us: down_us + uart_down_us + uart_up_us + up_us.max(chain_up_us),
            interval_us: down_us
                .max(up_us)
                .max(chain_up_us)
                .max(uart_down_us)
                .max(uart_up_us),
        }
    }

    pub fn throughput_mbps(&self) -> f64 {
        (self.payload_bytes * 8) as f64 / self.interval_us
    }
}

fn eth_us(payload: usize, bps: f64) -> f64 {
    let bytes = (ETH_FRAME_OVERHEAD + payload).max(ETH_MIN_FRAME) + ETH_PREAMBLE_AND_GAP;
    (bytes * 8) as f64 / bps * 1e6
}

fn uart_us(payload: usize, baudrate: u32) -> f64 {
    ((UART_FRAME_OVERHEAD + payload) * UART_BITS_PER_BYTE) as f64 / f64::from(baudrate) * 1e6
}
