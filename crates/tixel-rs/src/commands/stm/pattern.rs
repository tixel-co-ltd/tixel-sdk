use alloc::vec::Vec;
use tixel_rs_core::params::{BUFFER_SIZE_MIN, EMISSION_MAX_INDICES};
use tixel_rs_core::value::{
    Intensity, LoopBehavior, PatternBank, PatternIntensity, Phase, SamplingConfig, TransitionMode,
};

use crate::commands::operation::{
    ActivatePatternBank, ConfigPattern, WritePatternIntensity, WritePatternPacked,
    WritePatternPhase,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StmIntensity<'a> {
    Uniform(Intensity),
    SameForAllIndices(&'a [Vec<Intensity>]),
    PerIndex(&'a [Vec<Vec<Intensity>>]),
}

impl Default for StmIntensity<'_> {
    fn default() -> Self {
        StmIntensity::Uniform(Intensity::MAX)
    }
}

impl<'a> StmIntensity<'a> {
    fn for_pattern(self, index: usize) -> PatternIntensity<'a> {
        match self {
            StmIntensity::Uniform(intensity) => PatternIntensity::Uniform(intensity),
            StmIntensity::SameForAllIndices(intensities) => {
                PatternIntensity::PerDevice(intensities)
            }
            StmIntensity::PerIndex(intensities) => PatternIntensity::PerDevice(&intensities[index]),
        }
    }
}

impl From<Intensity> for StmIntensity<'_> {
    fn from(value: Intensity) -> Self {
        StmIntensity::Uniform(value)
    }
}

impl<'a> From<&'a [Vec<Intensity>]> for StmIntensity<'a> {
    fn from(value: &'a [Vec<Intensity>]) -> Self {
        StmIntensity::SameForAllIndices(value)
    }
}

impl<'a> From<&'a Vec<Vec<Intensity>>> for StmIntensity<'a> {
    fn from(value: &'a Vec<Vec<Intensity>>) -> Self {
        StmIntensity::SameForAllIndices(value.as_slice())
    }
}

impl<'a, const N: usize> From<&'a [Vec<Intensity>; N]> for StmIntensity<'a> {
    fn from(value: &'a [Vec<Intensity>; N]) -> Self {
        StmIntensity::SameForAllIndices(value.as_slice())
    }
}

impl<'a> From<&'a [Vec<Vec<Intensity>>]> for StmIntensity<'a> {
    fn from(value: &'a [Vec<Vec<Intensity>>]) -> Self {
        StmIntensity::PerIndex(value)
    }
}

impl<'a> From<&'a Vec<Vec<Vec<Intensity>>>> for StmIntensity<'a> {
    fn from(value: &'a Vec<Vec<Vec<Intensity>>>) -> Self {
        StmIntensity::PerIndex(value.as_slice())
    }
}

impl<'a, const N: usize> From<&'a [Vec<Vec<Intensity>>; N]> for StmIntensity<'a> {
    fn from(value: &'a [Vec<Vec<Intensity>>; N]) -> Self {
        StmIntensity::PerIndex(value.as_slice())
    }
}

#[derive(Clone, Debug)]
pub struct PatternStm<'a> {
    pub config: SamplingConfig,
    pub phases: &'a [Vec<Vec<Phase>>],
    pub intensities: StmIntensity<'a>,
    pub option: PatternStmOption,
}

impl<'a> PatternStm<'a> {
    #[must_use]
    pub fn new(
        config: SamplingConfig,
        phases: &'a [Vec<Vec<Phase>>],
        intensities: impl Into<StmIntensity<'a>>,
        option: PatternStmOption,
    ) -> Self {
        Self {
            config,
            phases,
            intensities: intensities.into(),
            option,
        }
    }
}

impl Command for PatternStm<'_> {
    fn expand(self, expansion: &mut Expansion<'_>) -> Result<(), Error> {
        let size = self.phases.len();
        if let StmIntensity::PerIndex(intensities) = self.intensities
            && intensities.len() != size
        {
            return Err(PayloadError::PatternStmLengthMismatch {
                phases: size,
                intensities: intensities.len(),
            }
            .into());
        }
        if !(BUFFER_SIZE_MIN..=EMISSION_MAX_INDICES).contains(&size) {
            return Err(PayloadError::PatternSizeOutOfRange { size }.into());
        }
        let bank = self.option.bank;
        for (index, phases) in self.phases.iter().enumerate() {
            let intensities = self.intensities.for_pattern(index);
            let index = index as u16;
            match self.option.encoding {
                PatternEncoding::Full => {
                    expansion.push_op(&WritePatternPhase {
                        bank,
                        index,
                        phases,
                    })?;
                    expansion.push_op(&WritePatternIntensity {
                        bank,
                        index,
                        intensities,
                    })?;
                }
                PatternEncoding::Packed62 => {
                    expansion.push_op(&WritePatternPacked {
                        bank,
                        index,
                        phases,
                        intensities,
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
