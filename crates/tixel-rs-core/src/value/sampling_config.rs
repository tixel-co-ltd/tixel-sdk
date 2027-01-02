#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_lossless
)]

use core::{num::NonZeroU16, time::Duration};

use tixel_firmware_protocol::params::{ULTRASOUND_FREQ_HZ, ULTRASOUND_PERIOD};

use crate::{common::freq::Freq, units::Hz};

#[derive(Debug, PartialEq, Clone, thiserror::Error)]
#[non_exhaustive]
pub enum SamplingConfigError {
    #[error("Sampling frequency ({0:?}) must divide the ultrasound frequency")]
    FreqInvalid(Freq),
    #[error("Sampling period ({0:?}) must be a multiple of the ultrasound period")]
    PeriodInvalid(Duration),
    #[error("Sampling frequency ({0:?}) is out of range ([{1:?}, {2:?}])")]
    FreqOutOfRange(Freq, Freq, Freq),
    #[error("Sampling period ({0:?}) is out of range ([{1:?}, {2:?}])")]
    PeriodOutOfRange(Duration, Duration, Duration),
}

const PERIOD_MAX: Duration =
    Duration::from_micros(u16::MAX as u64 * ULTRASOUND_PERIOD.as_micros() as u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SamplingConfig(NonZeroU16);

impl SamplingConfig {
    pub const FREQ_40K: Self = Self(NonZeroU16::MIN);
    pub const FREQ_4K: Self = Self(NonZeroU16::new(10).unwrap());

    #[must_use]
    pub const fn new(divide: NonZeroU16) -> Self {
        Self(divide)
    }

    pub fn from_freq(freq: Freq) -> Result<Self, SamplingConfigError> {
        let freq_max = ULTRASOUND_FREQ_HZ as f32 * Hz;
        let freq_min = freq_max / u16::MAX as f32;
        if !(freq_min..=freq_max).contains(&freq) {
            return Err(SamplingConfigError::FreqOutOfRange(
                freq, freq_min, freq_max,
            ));
        }
        let divide = ULTRASOUND_FREQ_HZ as f64 / freq.hz() as f64;
        let nearest = (divide + 0.5) as u16;
        if (divide - f64::from(nearest)).abs() > f64::from(nearest) * f32::EPSILON as f64 * 4.0 {
            return Err(SamplingConfigError::FreqInvalid(freq));
        }
        Ok(Self(NonZeroU16::new(nearest).unwrap_or(NonZeroU16::MIN)))
    }

    pub fn from_period(period: Duration) -> Result<Self, SamplingConfigError> {
        if !(ULTRASOUND_PERIOD..=PERIOD_MAX).contains(&period) {
            return Err(SamplingConfigError::PeriodOutOfRange(
                period,
                ULTRASOUND_PERIOD,
                PERIOD_MAX,
            ));
        }
        if !period
            .as_nanos()
            .is_multiple_of(ULTRASOUND_PERIOD.as_nanos())
        {
            return Err(SamplingConfigError::PeriodInvalid(period));
        }
        Ok(Self(
            NonZeroU16::new((period.as_nanos() / ULTRASOUND_PERIOD.as_nanos()) as u16)
                .unwrap_or(NonZeroU16::MIN),
        ))
    }

    #[must_use]
    pub const fn divide(self) -> NonZeroU16 {
        self.0
    }

    #[must_use]
    pub fn freq(self) -> Freq {
        ULTRASOUND_FREQ_HZ as f32 / self.0.get() as f32 * Hz
    }

    #[must_use]
    pub fn period(self) -> Duration {
        ULTRASOUND_PERIOD * u32::from(self.0.get())
    }
}
