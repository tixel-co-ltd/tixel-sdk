mod chain;
mod device;
mod playback;
mod silencer;
mod tables;
mod transport;
#[cfg(feature = "udp")]
mod udp;
mod unit;

pub use chain::{Chain, Destination};
pub use device::{Device, Drive};
pub use playback::{BankChange, ModulationPlayback, PatternPlayback, PlaybackConfig};
pub use silencer::{
    IntensitySilencer, PhaseSilencer, Silencer, SilencerMode, SilencerSetting, SilencerSettings,
};
pub use tables::{FociConfig, PWE_TABLE_DEFAULT, Position, expand_foci, mul_255};
pub use transport::{EmulatorTransport, WAVE_PERIOD, unit_addr};
#[cfg(feature = "udp")]
pub use udp::UdpEmulator;
pub use unit::{EMULATOR_FIRMWARE_VERSION, NUM_DEVICES_PER_UNIT, Unit};
