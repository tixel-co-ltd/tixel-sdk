use alloc::vec::Vec;
use tixel_rs_core::value::{PatternBank, PatternIntensity, Phase, TransitionMode};

use super::Command;
use super::operation::{ActivatePatternBank, HoldPattern, WritePatternFused, WritePatternPacked};
use crate::datagram::Expansion;
use crate::error::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PatternEncoding {
    #[default]
    Full,
    Packed62,
}

#[derive(Clone, Copy, Debug)]
pub struct Pattern<'a> {
    pub bank: PatternBank,
    pub phases: &'a [Vec<Phase>],
    pub intensities: PatternIntensity<'a>,
    pub transition_mode: TransitionMode,
    pub encoding: PatternEncoding,
}

impl<'a> Pattern<'a> {
    #[must_use]
    pub fn new(phases: &'a [Vec<Phase>], intensities: impl Into<PatternIntensity<'a>>) -> Self {
        Self::with_bank(PatternBank::B0, phases, intensities)
    }

    #[must_use]
    pub fn with_bank(
        bank: PatternBank,
        phases: &'a [Vec<Phase>],
        intensities: impl Into<PatternIntensity<'a>>,
    ) -> Self {
        Self {
            bank,
            phases,
            intensities: intensities.into(),
            transition_mode: TransitionMode::Immediate,
            encoding: PatternEncoding::Full,
        }
    }
}

impl Command for Pattern<'_> {
    fn expand(self, expansion: &mut Expansion<'_>) -> Result<(), Error> {
        let bank = self.bank;
        match self.encoding {
            PatternEncoding::Full => {
                expansion.push_op(&WritePatternFused {
                    bank,
                    transition_mode: self.transition_mode,
                    phases: self.phases,
                    intensities: self.intensities,
                })?;
            }
            PatternEncoding::Packed62 => {
                expansion.push_op(&WritePatternPacked {
                    bank,
                    index: 0,
                    phases: self.phases,
                    intensities: self.intensities,
                })?;
                expansion.push_op(&HoldPattern { bank })?;
                expansion.push_op(&ActivatePatternBank {
                    bank,
                    transition_mode: self.transition_mode,
                })?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use tixel_rs_core::protocol::Tag;
    use tixel_rs_core::value::{Intensity, PatternBank, Phase, TransitionMode};

    use crate::commands::{Distribution, Pattern, PatternEncoding};
    use crate::test_support::{geometry, payload, tags};
    use crate::{Error, Frames, PayloadError, Tixel};

    #[test]
    fn a_full_pattern_is_sent_as_one_fused_frame() {
        let geometry = geometry(2);
        let phases = geometry.phase_buffer();
        let intensities = geometry.intensity_buffer();
        let frames = Frames::encode(
            &geometry,
            Pattern {
                transition_mode: TransitionMode::Ext,
                ..Pattern::new(&phases, &intensities)
            },
        )
        .unwrap();
        assert_eq!(tags(&frames), vec![Tag::ArrayWritePatternFused]);
        let frame = frames.frame(0).unwrap();
        assert_eq!(frame.distribution(), Distribution::PerDevice);
        assert_eq!(
            &payload(&frames, 0, 1)[..2],
            &[0, TransitionMode::Ext.to_wire()]
        );
    }

    #[test]
    fn a_pattern_with_an_explicit_bank_writes_that_bank() {
        let geometry = geometry(1);
        let phases = geometry.phase_buffer();
        let intensities = geometry.intensity_buffer();
        let frames = Frames::encode(
            &geometry,
            Pattern::with_bank(PatternBank::B1, &phases, &intensities),
        )
        .unwrap();
        assert_eq!(payload(&frames, 0, 0)[0], 1);
    }

    #[test]
    fn a_packed_pattern_writes_one_command_per_sample() {
        let geometry = geometry(1);
        let phases = geometry.phase_buffer();
        let intensities = geometry.intensity_buffer();
        let frames = Frames::encode(
            &geometry,
            Pattern {
                encoding: PatternEncoding::Packed62,
                ..Pattern::new(&phases, &intensities)
            },
        )
        .unwrap();
        assert_eq!(
            tags(&frames),
            vec![
                Tag::ArrayWritePatternPacked,
                Tag::ArrayConfigPattern,
                Tag::ArrayChangePatternBank,
            ]
        );
        assert_eq!(
            frames.frame(0).unwrap().distribution(),
            Distribution::PerDevice
        );
    }

    #[test]
    fn pattern_rejects_wrong_buffer_shape() {
        let phases = vec![vec![Phase::ZERO; Tixel::NUM_TRANSDUCERS]];
        let intensities = vec![vec![Intensity::MAX; Tixel::NUM_TRANSDUCERS]];
        assert!(matches!(
            Frames::encode(&geometry(2), Pattern::new(&phases, &intensities)),
            Err(Error::InvalidPayload(PayloadError::DeviceDataOutOfRange {
                device: 1,
                len: 1
            }))
        ));
    }

    #[test]
    fn a_uniform_pattern_intensity_encodes_like_a_filled_buffer() {
        let geometry = geometry(2);
        let phases = geometry.phase_buffer();
        let filled = vec![vec![Intensity(0x42); Tixel::NUM_TRANSDUCERS]; 2];
        for encoding in [PatternEncoding::Full, PatternEncoding::Packed62] {
            let uniform = Frames::encode(
                &geometry,
                Pattern {
                    encoding,
                    ..Pattern::new(&phases, Intensity(0x42))
                },
            )
            .unwrap();
            let buffer = Frames::encode(
                &geometry,
                Pattern {
                    encoding,
                    ..Pattern::new(&phases, &filled)
                },
            )
            .unwrap();
            for device in 0..2 {
                assert_eq!(payload(&uniform, 0, device), payload(&buffer, 0, device));
            }
        }
    }
}
