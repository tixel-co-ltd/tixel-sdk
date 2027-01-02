mod clear;
mod config_id;
mod echo;
mod firmware;
mod foci;
mod heartbeat;
mod modulation;
mod output_mask;
mod pattern;
mod phase_correction;
mod pulse_width;
mod read_device_info;
mod read_firmware_version;
mod read_last_fault;
mod read_sync_diag;
mod realign;
mod silencer;
mod sync_terminal;

pub use clear::Clear;
pub use config_id::ConfigId;
pub use echo::Echo;
pub use firmware::{
    CheckFirmwareBuf, CommitFirmwareUpdate, FlashFirmware, UpdateFirmware, WriteFirmwareBuf,
};
pub use foci::{ConfigFociPattern, ConfigFociTransducers, FocusWord, WritePatternFoci};
pub use heartbeat::Heartbeat;
pub use modulation::{ChangeModulationBank, ConfigModulation, WriteModulationBuf};
pub use output_mask::WriteOutputMask;
pub use pattern::{
    ChangePatternBank, ConfigPattern, WritePatternFused, WritePatternIntensity, WritePatternPacked,
    WritePatternPhase,
};
pub use phase_correction::{
    ReadPhaseCorrection, RestorePhaseCorrection, StorePhaseCorrection, WritePhaseCorrection,
};
pub use pulse_width::WritePulseWidthBuf;
pub use read_device_info::ReadDeviceInfo;
pub use read_firmware_version::ReadFirmwareVersion;
pub use read_last_fault::ReadLastFault;
pub use read_sync_diag::ReadSyncDiag;
pub use realign::Realign;
pub use silencer::{ConfigSilencer, SilencerMode};
pub use sync_terminal::SyncTerminal;

use num_enum::FromPrimitive;
use zerocopy::{FromBytes, Immutable, IntoBytes, Unaligned};

#[derive(Clone, Copy, PartialEq, Eq, FromPrimitive)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[repr(u8)]
pub enum ArrayTag {
    ConfigId = 0x10,
    SyncTerminal = 0x11,
    Realign = 0x12,
    Clear = 0x13,
    FirmwareConfig = 0x16,

    WritePatternPhase = 0x20,
    WritePatternIntensity = 0x21,
    ConfigPattern = 0x22,
    ChangePatternBank = 0x23,
    ConfigFociPattern = 0x24,
    ConfigFociTransducers = 0x25,
    WritePatternFoci = 0x26,
    WritePatternPacked = 0x27,
    WritePatternFused = 0x28,

    WriteModulationBuf = 0x30,
    ConfigModulation = 0x31,
    WritePulseWidthBuf = 0x32,
    WriteOutputMask = 0x33,
    WritePhaseCorrection = 0x34,
    StorePhaseCorrection = 0x35,
    RestorePhaseCorrection = 0x36,
    ChangeModulationBank = 0x37,

    ConfigSilencer = 0x40,

    ReadFirmwareVersion = 0x80,
    ReadLastFault = 0x81,
    ReadSyncDiag = 0x82,
    ReadPhaseCorrection = 0x85,
    ReadDeviceInfo = 0x86,

    WriteFirmwareBuf = 0xE2,
    CheckFirmwareBuf = 0xE3,
    FlashFirmware = 0xE4,
    UpdateFirmware = 0xE5,
    CommitFirmwareUpdate = 0xE6,

    Echo = 0xF0,
    Heartbeat = 0xF1,

    #[num_enum(default)]
    Unknown = 0xFF,
}

pub trait ArrayInstruction: IntoBytes + Immutable + Unaligned {
    const TAG: ArrayTag;
    const TIMEOUT_MS: u16 = 150;
    type Response: FromBytes;
}
