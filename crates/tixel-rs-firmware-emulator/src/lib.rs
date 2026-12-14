mod block;
mod chain;
mod foci;
mod playback;
mod silencer;
mod transport;
#[cfg(feature = "udp")]
mod udp;
mod unit;

pub use block::{Block, Drive, PWE_TABLE_DEFAULT, mul_255};
pub use chain::{Chain, Destination, WAVE_PERIOD};
pub use foci::{FociConfig, Position, expand_foci};
pub use playback::{BankChange, ModulationPlayback, PatternPlayback, PlaybackConfig};
pub use silencer::{
    IntensitySilencer, PhaseSilencer, Silencer, SilencerMode, SilencerSetting, SilencerSettings,
};
pub use transport::{EmulatorTransport, unit_addr};
#[cfg(feature = "udp")]
pub use udp::UdpEmulator;
pub use unit::{EMULATOR_BOOTLOADER_VERSION, EMULATOR_FIRMWARE_VERSION, NUM_BLOCKS_PER_UNIT, Unit};
