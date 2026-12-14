use core::num::NonZeroU16;
use core::time::Duration;

use bytes::BytesMut;
use tixel_protocol::{
    ConfigSilencerRequest, SILENCER_DEFAULT_COMPLETION_STEPS_INTENSITY,
    SILENCER_DEFAULT_COMPLETION_STEPS_PHASE, SILENCER_FLAG_STRICT_MODE,
    SILENCER_MODE_FIXED_COMPLETION_TIME, SILENCER_MODE_FIXED_UPDATE_RATE,
    SILENCER_UPDATE_RATE_DISABLED,
};
use tixel_rs_core::common::ULTRASOUND_PERIOD;
use tixel_rs_core::geometry::Device;
use tixel_rs_core::protocol::Tag;
use zerocopy::IntoBytes;

use super::{Operation, Timing, sealed};
use crate::error::{Error, PayloadError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FixedCompletionTime {
    pub intensity: Duration,
    pub phase: Duration,
    pub strict_mode: bool,
}

impl Default for FixedCompletionTime {
    fn default() -> Self {
        Self {
            intensity: ULTRASOUND_PERIOD * u32::from(SILENCER_DEFAULT_COMPLETION_STEPS_INTENSITY),
            phase: ULTRASOUND_PERIOD * u32::from(SILENCER_DEFAULT_COMPLETION_STEPS_PHASE),
            strict_mode: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FixedUpdateRate {
    pub intensity: NonZeroU16,
    pub phase: NonZeroU16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SilencerConfig {
    FixedCompletionTime(FixedCompletionTime),
    FixedUpdateRate(FixedUpdateRate),
}

impl Default for SilencerConfig {
    fn default() -> Self {
        Self::FixedCompletionTime(FixedCompletionTime::default())
    }
}

impl From<FixedCompletionTime> for SilencerConfig {
    fn from(config: FixedCompletionTime) -> Self {
        Self::FixedCompletionTime(config)
    }
}

impl From<FixedUpdateRate> for SilencerConfig {
    fn from(config: FixedUpdateRate) -> Self {
        Self::FixedUpdateRate(config)
    }
}

impl SilencerConfig {
    fn request(self) -> Result<ConfigSilencerRequest, PayloadError> {
        let (mode, strict, phase, intensity) = match self {
            Self::FixedCompletionTime(c) => (
                SILENCER_MODE_FIXED_COMPLETION_TIME,
                c.strict_mode,
                completion_steps(c.phase)?,
                completion_steps(c.intensity)?,
            ),
            Self::FixedUpdateRate(c) => (
                SILENCER_MODE_FIXED_UPDATE_RATE,
                false,
                c.phase.get(),
                c.intensity.get(),
            ),
        };
        Ok(ConfigSilencerRequest {
            mode,
            flags: if strict { SILENCER_FLAG_STRICT_MODE } else { 0 },
            phase_value: phase.into(),
            intensity_value: intensity.into(),
        })
    }
}

fn completion_steps(time: Duration) -> Result<u16, PayloadError> {
    let period = ULTRASOUND_PERIOD.as_nanos();
    if !time.as_nanos().is_multiple_of(period) {
        return Err(PayloadError::SilencerCompletionTimeNotMultiple(time));
    }
    u16::try_from(time.as_nanos() / period)
        .ok()
        .filter(|&steps| steps != 0)
        .ok_or(PayloadError::SilencerCompletionTimeOutOfRange(time))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SetSilencer {
    pub config: SilencerConfig,
}

impl SetSilencer {
    #[must_use]
    pub fn new(config: impl Into<SilencerConfig>) -> Self {
        Self {
            config: config.into(),
        }
    }

    #[must_use]
    pub const fn disable() -> Self {
        const DISABLED: NonZeroU16 = NonZeroU16::new(SILENCER_UPDATE_RATE_DISABLED).unwrap();
        Self {
            config: SilencerConfig::FixedUpdateRate(FixedUpdateRate {
                intensity: DISABLED,
                phase: DISABLED,
            }),
        }
    }
}

impl sealed::Sealed for SetSilencer {}

impl Operation for SetSilencer {
    fn tag(&self) -> Tag {
        Tag::ArrayConfigSilencer
    }

    fn encode(&self, _device: &Device, out: &mut BytesMut) -> Result<(), Error> {
        out.extend_from_slice(self.config.request()?.as_bytes());
        Ok(())
    }

    #[allow(private_interfaces)]
    fn timing(&self) -> Option<Timing> {
        let request = self.config.request().ok()?;
        (request.flags & SILENCER_FLAG_STRICT_MODE != 0).then(|| Timing::SilencerCompletion {
            phase_steps: request.phase_value.get(),
            intensity_steps: request.intensity_value.get(),
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::Frames;
    use crate::commands::Distribution;
    use crate::test_support::{geometry, payload};

    use super::*;

    fn request(config: impl Into<SilencerConfig>) -> ConfigSilencerRequest {
        config.into().request().unwrap()
    }

    #[test]
    fn the_default_completes_the_phase_in_one_millisecond_and_the_intensity_in_250_microseconds() {
        let config = FixedCompletionTime::default();
        assert_eq!(config.phase, Duration::from_millis(1));
        assert_eq!(config.intensity, Duration::from_micros(250));
        let req = request(config);
        assert_eq!(req.mode, SILENCER_MODE_FIXED_COMPLETION_TIME);
        assert_eq!(req.flags, SILENCER_FLAG_STRICT_MODE);
        assert_eq!(req.phase_value.get(), 40);
        assert_eq!(req.intensity_value.get(), 10);
    }

    #[test]
    fn completion_time_converts_whole_periods_to_steps() {
        assert_eq!(completion_steps(Duration::from_micros(25)), Ok(1));
        assert_eq!(completion_steps(Duration::from_millis(1)), Ok(40));
        assert_eq!(completion_steps(ULTRASOUND_PERIOD * 65535), Ok(u16::MAX));
    }

    #[test]
    fn a_completion_time_that_is_not_a_whole_period_is_rejected() {
        for time in [Duration::from_micros(1), Duration::from_micros(26)] {
            assert_eq!(
                completion_steps(time),
                Err(PayloadError::SilencerCompletionTimeNotMultiple(time))
            );
        }
    }

    #[test]
    fn a_completion_time_outside_the_wire_range_is_rejected() {
        for time in [Duration::ZERO, ULTRASOUND_PERIOD * 65536] {
            assert_eq!(
                completion_steps(time),
                Err(PayloadError::SilencerCompletionTimeOutOfRange(time))
            );
        }
    }

    #[test]
    fn disable_uses_a_saturated_update_rate_on_both_axes() {
        let req = SetSilencer::disable().config.request().unwrap();
        assert_eq!(req.mode, SILENCER_MODE_FIXED_UPDATE_RATE);
        assert_eq!(req.flags, 0);
        assert_eq!(req.phase_value.get(), SILENCER_UPDATE_RATE_DISABLED);
        assert_eq!(req.intensity_value.get(), SILENCER_UPDATE_RATE_DISABLED);
    }

    #[test]
    fn a_relaxed_completion_time_drops_the_strict_flag() {
        let req = request(FixedCompletionTime {
            strict_mode: false,
            ..Default::default()
        });
        assert_eq!(req.flags, 0);
    }

    #[test]
    fn silencer_encodes_the_mode_and_both_axis_values() {
        let frames = Frames::encode(&geometry(1), SetSilencer::default()).unwrap();
        assert_eq!(frames.len(), 1);
        let frame = frames.frame(0).unwrap();
        assert_eq!(frame.datagrams()[0].tag, Tag::ArrayConfigSilencer);
        assert_eq!(frame.distribution(), Distribution::Broadcast);
        assert_eq!(payload(&frames, 0, 0), vec![1, 1, 40, 0, 10, 0]);

        let relaxed = Frames::encode(
            &geometry(1),
            SetSilencer::new(FixedCompletionTime {
                strict_mode: false,
                ..FixedCompletionTime::default()
            }),
        )
        .unwrap();
        assert_eq!(payload(&relaxed, 0, 0), vec![1, 0, 40, 0, 10, 0]);
    }

    #[test]
    fn a_disabled_silencer_encodes_a_saturated_update_rate() {
        let frames = Frames::encode(&geometry(1), SetSilencer::disable()).unwrap();
        assert_eq!(payload(&frames, 0, 0), vec![0, 0, 0x00, 0xFF, 0x00, 0xFF]);
    }
}
