mod block;
mod chain;
mod playback;
mod silencer;
mod tables;
mod transport;
#[cfg(feature = "udp")]
mod udp;
mod unit;

pub use block::{Block, Drive};
pub use chain::{Chain, Destination};
pub use playback::{BankChange, ModulationPlayback, PatternPlayback, PlaybackConfig};
pub use silencer::{
    IntensitySilencer, PhaseSilencer, Silencer, SilencerMode, SilencerSetting, SilencerSettings,
};
pub use tables::{FociConfig, PWE_TABLE_DEFAULT, Position, expand_foci, mul_255};
pub use transport::{EmulatorTransport, WAVE_PERIOD, unit_addr};
#[cfg(feature = "udp")]
pub use udp::UdpEmulator;
pub use unit::{EMULATOR_BOOTLOADER_VERSION, EMULATOR_FIRMWARE_VERSION, NUM_BLOCKS_PER_UNIT, Unit};
