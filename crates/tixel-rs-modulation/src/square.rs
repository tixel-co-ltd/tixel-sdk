#![allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]

use tixel_rs_core::common::Freq;
use tixel_rs_core::value::SamplingConfig;

use crate::error::ModulationError;
use crate::sampling::samples_and_cycles;

#[derive(Clone, Debug, PartialEq)]
pub struct SquareOption {
    pub low: u8,
    pub high: u8,
    pub duty: f32,
}

impl Default for SquareOption {
    fn default() -> Self {
        Self {
            low: u8::MIN,
            high: u8::MAX,
            duty: 0.5,
        }
    }
}

pub fn square(
    freq: Freq,
    option: &SquareOption,
    config: SamplingConfig,
    dst: &mut Vec<u8>,
) -> Result<(), ModulationError> {
    if !(0.0..=1.0).contains(&option.duty) {
        return Err(ModulationError::DutyOutOfRange { duty: option.duty });
    }

    let (n, rep) = samples_and_cycles(freq, config)?;

    dst.clear();
    dst.reserve(n);
    dst.extend((0..rep).flat_map(|i| {
        let size = ((n as u64 + i) / rep) as usize;
        let n_high = (size as f32 * option.duty) as usize;
        core::iter::repeat_n(option.high, n_high)
            .chain(core::iter::repeat_n(option.low, size - n_high))
    }));
    Ok(())
}
