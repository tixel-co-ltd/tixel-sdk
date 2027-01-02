#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_lossless
)]

use core::f32::consts::PI;

use tixel_rs_core::common::{Angle, Freq};
use tixel_rs_core::value::SamplingConfig;

use crate::error::ModulationError;
use crate::quantize::quantize;
use crate::sampling::samples_and_cycles;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SineOption {
    pub amplitude: u8,
    pub offset: u8,
    pub phase: Angle,
    pub clamp: bool,
}

impl Default for SineOption {
    fn default() -> Self {
        Self {
            amplitude: 0xFF,
            offset: 0x80,
            phase: Angle::ZERO,
            clamp: false,
        }
    }
}

pub(crate) fn sine_samples(
    freq: Freq,
    option: SineOption,
    config: SamplingConfig,
) -> Result<impl ExactSizeIterator<Item = f32>, ModulationError> {
    let (n, rep) = samples_and_cycles(freq, config)?;

    let amplitude = f32::from(option.amplitude);
    let offset = f32::from(option.offset);
    let phase = option.phase.rad();

    Ok((0..n).map(move |i| {
        let t = ((rep * i as u64) % n as u64) as f32 / n as f32;
        (amplitude / 2.0 * (2.0 * PI * t + phase).sin()) + offset
    }))
}

pub fn sine(
    freq: Freq,
    option: &SineOption,
    config: SamplingConfig,
    dst: &mut Vec<u8>,
) -> Result<(), ModulationError> {
    quantize(sine_samples(freq, *option, config)?, option.clamp, dst)
}
