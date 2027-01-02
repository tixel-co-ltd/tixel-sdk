#![allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]

use tixel_firmware_protocol::array::MOD_BUF_SIZE;
use tixel_rs_core::common::Freq;
use tixel_rs_core::value::SamplingConfig;

use crate::error::ModulationError;
use crate::quantize::quantize;
use crate::sine::{SineOption, sine_samples};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SineComponent {
    pub freq: Freq,
    pub option: SineOption,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct FourierOption {
    pub scale_factor: Option<f32>,
    pub clamp: bool,
    pub offset: u8,
}

pub fn fourier(
    components: &[SineComponent],
    option: &FourierOption,
    config: SamplingConfig,
    dst: &mut Vec<u8>,
) -> Result<(), ModulationError> {
    if components.is_empty() {
        return Err(ModulationError::FourierComponentsEmpty);
    }

    let buffers = components
        .iter()
        .map(|c| sine_samples(c.freq, c.option, config).map(Iterator::collect::<Vec<f32>>))
        .collect::<Result<Vec<_>, ModulationError>>()?;

    let scale = option.scale_factor.unwrap_or(1.0 / buffers.len() as f32);
    let offset = f32::from(option.offset);

    let len = buffers
        .iter()
        .try_fold(1usize, |acc, b| {
            acc.checked_mul(b.len() / gcd(acc, b.len()))
                .filter(|&len| len <= MOD_BUF_SIZE)
        })
        .ok_or(ModulationError::FourierPeriodTooLong { max: MOD_BUF_SIZE })?;
    let mut acc = vec![0f32; len];
    for buf in &buffers {
        for (a, b) in acc.iter_mut().zip(buf.iter().cycle()) {
            *a += *b;
        }
    }

    let samples = acc.into_iter().map(|v| v * scale + offset);
    quantize(samples, option.clamp, dst)
}

const fn gcd(mut a: usize, mut b: usize) -> usize {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}
