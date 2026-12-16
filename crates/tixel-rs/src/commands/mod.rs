#[cfg(feature = "std")]
use alloc::boxed::Box;
use alloc::vec::Vec;
mod modulation;
pub(crate) mod operation;
mod pattern;
mod read;
mod request;
pub(crate) mod stm;

pub use modulation::Modulation;
pub use operation::{
    ActivateModulationBank, ActivatePatternBank, Clear, ConfigFociPattern, ConfigFociTransducers,
    ConfigModulation, ConfigPattern, ConfigureFociGeometry, Distribution, FixedCompletionTime,
    FixedUpdateRate, Operation, PWE_TABLE_SIZE, ReleaseFailsafe, SetOutputMask, SetPhaseCorrection,
    SetPulseWidthTable, SetSilencer, SilencerConfig, Synchronize, WriteFociBuffer,
    WriteModulationBuffer, WritePatternFused, WritePatternIntensity, WritePatternPacked,
    WritePatternPhase,
};
pub use pattern::{Pattern, PatternEncoding};
pub use read::{
    EnableSync, Heartbeat, ReadConfig, ReadDeviceInfo, ReadFirmwareVersion, ReadSyncStatus,
    RestorePhaseCorrection, SetConfig, StorePhaseCorrection,
};
#[doc(hidden)]
pub use request::{Decode, Replies, expand_instruction};
pub use request::{Request, ToAll, ToOne};
pub(crate) use request::{check_all, decode, exactly};
pub use stm::{FociStm, FociStmOption, PatternStm, PatternStmOption, StmIntensity};

pub use crate::datagram::{Each, Expansion, each};
use crate::error::Error;

pub trait Command {
    fn expand(self, expansion: &mut Expansion<'_>) -> Result<(), Error>;

    #[cfg(feature = "std")]
    #[must_use]
    fn boxed<'a>(self) -> BoxedCommand<'a>
    where
        Self: Sized + Send + 'a,
    {
        BoxedCommand(Box::new(self))
    }
}

impl<O: Operation> Command for O {
    fn expand(self, expansion: &mut Expansion<'_>) -> Result<(), Error> {
        expansion.push_op(&self)
    }
}

#[cfg(feature = "std")]
trait DynCommand {
    fn expand_boxed(self: Box<Self>, expansion: &mut Expansion<'_>) -> Result<(), Error>;
}

#[cfg(feature = "std")]
impl<C: Command> DynCommand for C {
    fn expand_boxed(self: Box<Self>, expansion: &mut Expansion<'_>) -> Result<(), Error> {
        (*self).expand(expansion)
    }
}

#[cfg(feature = "std")]
pub struct BoxedCommand<'a>(Box<dyn DynCommand + Send + 'a>);

#[cfg(feature = "std")]
impl Command for BoxedCommand<'_> {
    fn expand(self, expansion: &mut Expansion<'_>) -> Result<(), Error> {
        self.0.expand_boxed(expansion)
    }
}

impl<C: Command> Command for Vec<C> {
    fn expand(self, expansion: &mut Expansion<'_>) -> Result<(), Error> {
        for cmd in self {
            expansion.push(cmd)?;
        }
        Ok(())
    }
}

impl<C: Command, const N: usize> Command for [C; N] {
    fn expand(self, expansion: &mut Expansion<'_>) -> Result<(), Error> {
        for cmd in self {
            expansion.push(cmd)?;
        }
        Ok(())
    }
}

impl<C: Command + Clone> Command for &[C] {
    fn expand(self, expansion: &mut Expansion<'_>) -> Result<(), Error> {
        for cmd in self {
            expansion.push(cmd.clone())?;
        }
        Ok(())
    }
}

macro_rules! impl_command_for_tuple {
    ($($name:ident),+) => {
        impl<$($name: Command),+> Command for ($($name,)+) {
            #[allow(non_snake_case)]
            fn expand(self, expansion: &mut Expansion<'_>) -> Result<(), Error> {
                let ($($name,)+) = self;
                $(expansion.push($name)?;)+
                Ok(())
            }
        }
    };
}

impl_command_for_tuple!(A, B);
impl_command_for_tuple!(A, B, C);
impl_command_for_tuple!(A, B, C, D);
impl_command_for_tuple!(A, B, C, D, E);
impl_command_for_tuple!(A, B, C, D, E, F);
impl_command_for_tuple!(A, B, C, D, E, F, G);
impl_command_for_tuple!(A, B, C, D, E, F, G, H);
