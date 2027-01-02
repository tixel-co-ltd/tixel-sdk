use std::vec::Vec;

use tixel_firmware_protocol::{
    array::{
        PATTERN_MAX_SAMPLES,
        instruction::{self},
    },
    value::{Bank, Drive},
};
use tixel_rs_core::{
    geometry::Geometry,
    value::{LoopBehavior, PatternIntensity, Phase, SamplingConfig, TransitionMode},
};

use super::payload::{broadcast, check_samples, check_shape, impl_command, lanes, per_device};
use crate::controller::Payload;
use crate::error::PayloadError;

const MAX_SAMPLES: usize = PATTERN_MAX_SAMPLES as usize;

fn check_intensities(
    intensities: PatternIntensity<'_>,
    geometry: &Geometry,
) -> Result<(), PayloadError> {
    match intensities {
        PatternIntensity::Uniform(_) => Ok(()),
        PatternIntensity::PerDevice(intensities) => check_shape(intensities, geometry),
    }
}

fn drive(
    phases: &[Vec<Phase>],
    intensities: PatternIntensity<'_>,
    device: usize,
    transducer: usize,
) -> Drive {
    Drive {
        phase: phases[device][transducer].0,
        intensity: intensities.get(device, transducer).0,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Pattern<'a> {
    pub bank: Bank,
    pub phases: &'a [Vec<Phase>],
    pub intensities: PatternIntensity<'a>,
    pub transition_mode: TransitionMode,
}

impl<'a> Pattern<'a> {
    #[must_use]
    pub fn new(phases: &'a [Vec<Phase>], intensities: impl Into<PatternIntensity<'a>>) -> Self {
        Self {
            bank: Bank::B0,
            phases,
            intensities: intensities.into(),
            transition_mode: TransitionMode::Immediate,
        }
    }

    fn frames(&self, geometry: &Geometry) -> Result<Vec<Payload>, PayloadError> {
        check_shape(self.phases, geometry)?;
        check_intensities(self.intensities, geometry)?;
        Ok(vec![per_device(geometry, |device| {
            lanes(|transducer| drive(self.phases, self.intensities, device, transducer)).map(
                |data| instruction::WritePatternFused {
                    bank: self.bank as u8,
                    transition_mode: self.transition_mode.to_wire(),
                    data,
                },
            )
        })])
    }
}

#[derive(Clone, Copy, Debug)]
pub struct WritePatternPhase<'a> {
    pub bank: Bank,
    pub index: usize,
    pub phases: &'a [Vec<Phase>],
}

impl WritePatternPhase<'_> {
    pub(super) fn frames(&self, geometry: &Geometry) -> Result<Vec<Payload>, PayloadError> {
        check_samples(self.index, 1, MAX_SAMPLES)?;
        check_shape(self.phases, geometry)?;
        Ok(vec![per_device(geometry, |device| {
            lanes(|transducer| self.phases[device][transducer].0)
                .map(|data| instruction::WritePatternPhase::new(self.bank as u8, self.index, data))
        })])
    }
}

#[derive(Clone, Copy, Debug)]
pub struct WritePatternIntensity<'a> {
    pub bank: Bank,
    pub index: usize,
    pub intensities: PatternIntensity<'a>,
}

impl WritePatternIntensity<'_> {
    pub(super) fn frames(&self, geometry: &Geometry) -> Result<Vec<Payload>, PayloadError> {
        check_samples(self.index, 1, MAX_SAMPLES)?;
        check_intensities(self.intensities, geometry)?;
        Ok(vec![per_device(geometry, |device| {
            lanes(|transducer| self.intensities.get(device, transducer).0).map(|data| {
                instruction::WritePatternIntensity::new(self.bank as u8, self.index, data)
            })
        })])
    }
}

#[derive(Clone, Copy, Debug)]
pub struct WritePatternPacked<'a> {
    pub bank: Bank,
    pub index: usize,
    pub phases: &'a [Vec<Phase>],
    pub intensities: PatternIntensity<'a>,
}

impl WritePatternPacked<'_> {
    pub(super) fn frames(&self, geometry: &Geometry) -> Result<Vec<Payload>, PayloadError> {
        check_samples(self.index, 1, MAX_SAMPLES)?;
        check_shape(self.phases, geometry)?;
        check_intensities(self.intensities, geometry)?;
        Ok(vec![per_device(geometry, |device| {
            lanes(|transducer| drive(self.phases, self.intensities, device, transducer).pack())
                .map(|data| instruction::WritePatternPacked::new(self.bank as u8, self.index, data))
        })])
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ConfigPattern {
    pub bank: Bank,
    pub config: SamplingConfig,
    pub size: usize,
    pub loop_behavior: LoopBehavior,
}

impl ConfigPattern {
    pub(super) fn frames(&self, _geometry: &Geometry) -> Result<Vec<Payload>, PayloadError> {
        check_samples(0, self.size, MAX_SAMPLES)?;
        Ok(vec![broadcast(instruction::ConfigPattern::new(
            self.bank,
            self.config.divide().get(),
            self.size,
            self.loop_behavior,
        ))])
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ChangePatternBank {
    pub bank: Bank,
    pub transition_mode: TransitionMode,
}

impl ChangePatternBank {
    fn frames(&self, _geometry: &Geometry) -> Result<Vec<Payload>, PayloadError> {
        Ok(vec![broadcast(instruction::ChangePatternBank {
            bank: self.bank as u8,
            transition_mode: self.transition_mode.to_wire(),
        })])
    }
}

impl_command!(
    Pattern<'_>,
    WritePatternPhase<'_>,
    WritePatternIntensity<'_>,
    WritePatternPacked<'_>,
    ConfigPattern,
    ChangePatternBank,
);
