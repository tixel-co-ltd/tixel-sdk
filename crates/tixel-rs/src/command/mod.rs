mod clear;
mod error;
mod failsafe;
mod modulation;
mod output_mask;
mod pattern;
mod payload;
mod phase_corr;
mod pulse_width;
mod read_firmware_version;
mod read_unit_info;
mod silencer;
mod stm;
mod synchronize;

pub use clear::Clear;
pub use error::ResponseError;
pub use failsafe::{ConfigFailsafe, ReadFailsafe};
pub use modulation::{ChangeModulationBank, ConfigModulation, Modulation, WriteModulationBuf};
pub use output_mask::WriteOutputMask;
pub use pattern::{
    ChangePatternBank, ConfigPattern, Pattern, WritePatternIntensity, WritePatternPacked,
    WritePatternPhase,
};
pub use phase_corr::{
    ReadPhaseCorrection, RestorePhaseCorrection, StorePhaseCorrection, WritePhaseCorrection,
};
pub use pulse_width::WritePulseWidthTable;
pub use read_firmware_version::ReadFirmwareVersion;
pub use read_unit_info::{ReadUnitInfo, UnitInfo};
pub use silencer::ConfigSilencer;
pub use stm::{
    ConfigFociPattern, ConfigFociTransducers, FociStm, PatternEncoding, PatternStm, StmIntensity,
    WritePatternFoci,
};
pub use synchronize::Synchronize;

use tixel_firmware_protocol::gateway::GatewayInstruction;

use crate::{Error, controller::Controller};

pub trait Command {
    type Output;
    fn run(self, c: &Controller) -> impl Future<Output = Result<Self::Output, Error>> + Send;
}

impl<I> Command for I
where
    I: GatewayInstruction + Send + 'static,
{
    type Output = Vec<I::Response>;

    fn run(self, c: &Controller) -> impl Future<Output = Result<Self::Output, Error>> + Send {
        c.dispatch(self, None)
    }
}
