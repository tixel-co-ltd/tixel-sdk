use core::time::Duration;

pub const BOOT_ERROR_FLASH: u32 = 1;
pub const BOOT_ERROR_BAD_MAGIC: u32 = 2;
pub const BOOT_ERROR_INVALID_IMAGE: u32 = 3;
pub const BOOT_ERROR_CLOCK: u32 = 4;
pub const BOOT_ERROR_FAULT: u32 = 5;

pub const PWE_TABLE_SIZE: usize = 256;
pub const MAX_PULSE_WIDTH: u8 = 128;

pub const ULTRASOUND_FREQ_HZ: u32 = 40_000;
pub const ULTRASOUND_PERIOD: Duration =
    Duration::from_nanos(1_000_000_000 / ULTRASOUND_FREQ_HZ as u64);

pub const CRC32_ALGORITHM: crc::Algorithm<u32> = crc::CRC_32_ISCSI;
