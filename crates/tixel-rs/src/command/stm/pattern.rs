use std::vec::Vec;

use tixel_firmware_protocol::{array::PATTERN_MAX_SAMPLES, value::Bank};
use tixel_rs_core::value::{
    Intensity, LoopBehavior, PatternIntensity, Phase, SamplingConfig, TransitionMode,
};

use crate::{
    Error,
    command::{ChangePatternBank, Command, ConfigPattern, WritePatternPacked},
};
use crate::{command::payload::check_samples, controller::Controller};
use crate::{
    command::{WritePatternIntensity, WritePatternPhase},
    error::PayloadError,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PatternEncoding {
    #[default]
    Full,
    Packed62,
}

#[derive(Clone, Copy, Debug)]
pub enum StmIntensity<'a> {
    Uniform(Intensity),
    SameForAllSamples(&'a [Vec<Intensity>]),
    PerSample(&'a [Vec<Vec<Intensity>>]),
}

impl StmIntensity<'_> {
    fn sample(&self, index: usize) -> PatternIntensity<'_> {
        match self {
            Self::Uniform(intensity) => PatternIntensity::Uniform(*intensity),
            Self::SameForAllSamples(intensities) => PatternIntensity::PerDevice(intensities),
            Self::PerSample(intensities) => PatternIntensity::PerDevice(&intensities[index]),
        }
    }
}

impl From<Intensity> for StmIntensity<'_> {
    fn from(intensity: Intensity) -> Self {
        Self::Uniform(intensity)
    }
}

impl<'a> From<&'a Vec<Vec<Intensity>>> for StmIntensity<'a> {
    fn from(intensities: &'a Vec<Vec<Intensity>>) -> Self {
        Self::SameForAllSamples(intensities)
    }
}

impl<'a> From<&'a Vec<Vec<Vec<Intensity>>>> for StmIntensity<'a> {
    fn from(intensities: &'a Vec<Vec<Vec<Intensity>>>) -> Self {
        Self::PerSample(intensities)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PatternStm<'a> {
    pub bank: Bank,
    pub config: SamplingConfig,
    pub phases: &'a [Vec<Vec<Phase>>],
    pub intensities: StmIntensity<'a>,
    pub encoding: PatternEncoding,
    pub loop_behavior: LoopBehavior,
    pub transition_mode: TransitionMode,
}

impl<'a> PatternStm<'a> {
    #[must_use]
    pub fn new(
        config: SamplingConfig,
        phases: &'a [Vec<Vec<Phase>>],
        intensities: impl Into<StmIntensity<'a>>,
    ) -> Self {
        Self {
            bank: Bank::B0,
            config,
            phases,
            intensities: intensities.into(),
            encoding: PatternEncoding::Full,
            loop_behavior: LoopBehavior::Infinite,
            transition_mode: TransitionMode::Immediate,
        }
    }
}

impl Command for PatternStm<'_> {
    type Output = ();

    async fn run(self, c: &Controller) -> Result<(), Error> {
        let bank = self.bank;
        let size = self.phases.len();
        check_samples(0, size, usize::from(PATTERN_MAX_SAMPLES))?;
        if let StmIntensity::PerSample(intensities) = self.intensities
            && intensities.len() != size
        {
            return Err(PayloadError::StmLengthMismatch {
                phases: size,
                intensities: intensities.len(),
            }
            .into());
        }
        let geometry = c.geometry();
        let mut frames = Vec::new();
        for (index, phases) in self.phases.iter().enumerate() {
            let intensities = self.intensities.sample(index);
            match self.encoding {
                PatternEncoding::Full => {
                    let phase = WritePatternPhase {
                        bank,
                        index,
                        phases,
                    };
                    let intensity = WritePatternIntensity {
                        bank,
                        index,
                        intensities,
                    };
                    frames.extend(phase.frames(geometry)?);
                    frames.extend(intensity.frames(geometry)?);
                }
                PatternEncoding::Packed62 => {
                    let packed = WritePatternPacked {
                        bank,
                        index,
                        phases,
                        intensities,
                    };
                    frames.extend(packed.frames(geometry)?);
                }
            }
        }
        c.send_frames(frames).await?;
        c.send(ConfigPattern {
            bank,
            config: self.config,
            size,
            loop_behavior: self.loop_behavior,
        })
        .await?;
        c.send(ChangePatternBank {
            bank,
            transition_mode: self.transition_mode,
        })
        .await
    }
}
