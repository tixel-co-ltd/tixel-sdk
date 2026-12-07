use alloc::vec::Vec;
use tixel_rs_core::params::{BUFFER_SIZE_MIN, EMISSION_MAX_INDICES};
use tixel_rs_core::value::{Emission, LoopBehavior, PatternBank, SamplingConfig, TransitionMode};

use crate::commands::operation::{
    ActivatePatternBank, ConfigPattern, EmissionComponent, WritePatternComponent,
    WritePatternPacked,
};
use crate::commands::{Command, PatternEncoding};
use crate::datagram::Expansion;
use crate::error::{Error, PayloadError};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PatternStmOption {
    pub bank: PatternBank,
    pub loop_behavior: LoopBehavior,
    pub transition_mode: TransitionMode,
    pub encoding: PatternEncoding,
}

#[derive(Clone, Debug)]
pub struct PatternStm<'a> {
    pub config: SamplingConfig,
    pub samples: &'a [Vec<Vec<Emission>>],
    pub option: PatternStmOption,
}

impl<'a> PatternStm<'a> {
    #[must_use]
    pub const fn new(
        config: SamplingConfig,
        samples: &'a [Vec<Vec<Emission>>],
        option: PatternStmOption,
    ) -> Self {
        Self {
            config,
            samples,
            option,
        }
    }
}

impl Command for PatternStm<'_> {
    fn expand(self, expansion: &mut Expansion<'_>) -> Result<(), Error> {
        let size = self.samples.len();
        if !(BUFFER_SIZE_MIN..=EMISSION_MAX_INDICES).contains(&size) {
            return Err(PayloadError::PatternSizeOutOfRange { size }.into());
        }
        let bank = self.option.bank;
        for (index, emissions) in self.samples.iter().enumerate() {
            let index = index as u16;
            match self.option.encoding {
                PatternEncoding::Full => {
                    for component in [EmissionComponent::Phase, EmissionComponent::Intensity] {
                        expansion.push_op(&WritePatternComponent {
                            component,
                            bank,
                            index,
                            emissions,
                        })?;
                    }
                }
                PatternEncoding::Packed62 => {
                    expansion.push_op(&WritePatternPacked {
                        bank,
                        index,
                        emissions,
                    })?;
                }
            }
        }
        expansion
            .push(ConfigPattern {
                bank,
                config: self.config,
                size,
                loop_behavior: self.option.loop_behavior,
            })?
            .push(ActivatePatternBank {
                bank,
                transition_mode: self.option.transition_mode,
            })?;
        Ok(())
    }
}
