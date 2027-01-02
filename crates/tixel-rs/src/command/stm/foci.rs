use tixel_firmware_protocol::{
    array::{
        NUM_BLOCKS_PER_LANE, PATTERN_MAX_SAMPLES,
        instruction::{self, FocusWord},
    },
    value::Bank,
};
use tixel_rs_core::{
    common::Velocity,
    geometry::{Geometry, Point3},
    value::{ControlPoints, LoopBehavior, SamplingConfig, TransitionMode},
};

use crate::{
    Error,
    command::{
        ChangePatternBank, Command, ConfigPattern,
        payload::{broadcast, check_samples, impl_command, lanes, per_device},
    },
    controller::Payload,
};
use crate::{PayloadError, controller::Controller};

const DEFAULT_SOUND_SPEED: Velocity = Velocity::from_m_s(340.0);

const MAX_FOCI: usize = instruction::ConfigFociPattern::MAX_FOCI as usize;

#[derive(Clone, Copy, Debug)]
pub struct ConfigFociPattern {
    pub num_foci: usize,
    pub coord_shift: u8,
    pub sound_speed: Velocity,
}

impl ConfigFociPattern {
    pub(super) fn for_points(
        geometry: &Geometry,
        points: &[ControlPoints],
        sound_speed: Velocity,
    ) -> Result<Self, PayloadError> {
        let span = {
            fn bounds(
                points: impl Iterator<Item = Point3<f32>>,
            ) -> Result<[(i32, i32); 3], PayloadError> {
                let mut bounds = [(i32::MAX, i32::MIN); 3];
                for point in points {
                    for ((min, max), coord) in bounds.iter_mut().zip(quantize(point)?) {
                        *min = coord.min(*min);
                        *max = coord.max(*max);
                    }
                }
                Ok(bounds)
            }

            let transducers = bounds(geometry.iter().flat_map(|d| d.positions()).copied())?;
            let foci = bounds(points.iter().flat_map(|s| &s.points).map(|p| p.point))?;
            Ok((0..3)
                .map(|axis| {
                    let forward = foci[axis].1.saturating_sub(transducers[axis].0);
                    let backward = transducers[axis].1.saturating_sub(foci[axis].0);
                    forward.max(backward).max(0) as u32
                })
                .max()
                .unwrap_or(0))
        }?;
        let coord_shift = (0..=instruction::ConfigFociPattern::MAX_COORD_SHIFT)
            .find(|shift| {
                span.div_ceil(1 << shift) <= instruction::ConfigFociPattern::MAX_AXIS_DELTA
            })
            .ok_or(PayloadError::FociTooFar {
                mm: span as f32 * instruction::ConfigFociPattern::COORD_LSB_MM,
            })?;
        Ok(Self {
            num_foci: num_foci(points)?,
            coord_shift,
            sound_speed,
        })
    }

    pub(super) fn frames(&self, _geometry: &Geometry) -> Result<Vec<Payload>, PayloadError> {
        if !(1..=MAX_FOCI).contains(&self.num_foci) {
            return Err(PayloadError::NumFociOutOfRange {
                num_foci: self.num_foci,
            });
        }
        if self.coord_shift > instruction::ConfigFociPattern::MAX_COORD_SHIFT {
            return Err(PayloadError::CoordShiftOutOfRange {
                coord_shift: self.coord_shift,
            });
        }
        let sound_speed =
            (self.sound_speed.m_s() * instruction::ConfigFociPattern::SOUND_SPEED_SCALE).round();
        if !(1.0..=f32::from(u16::MAX)).contains(&sound_speed) {
            return Err(PayloadError::SoundSpeedOutOfRange {
                m_per_s: self.sound_speed.m_s(),
            });
        }
        Ok(vec![broadcast(instruction::ConfigFociPattern::new(
            self.num_foci as u8,
            self.coord_shift,
            sound_speed as u16,
        ))])
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ConfigFociTransducers;

impl ConfigFociTransducers {
    fn frames(&self, geometry: &Geometry) -> Result<Vec<Payload>, PayloadError> {
        let words = geometry
            .iter()
            .map(|device| {
                device
                    .positions()
                    .iter()
                    .map(|&position| Ok(FocusWord::new(quantize(position)?, 0)))
                    .collect()
            })
            .collect::<Result<Vec<Vec<_>>, PayloadError>>()?;
        Ok((0..NUM_BLOCKS_PER_LANE)
            .map(|block| {
                per_device(geometry, |device| {
                    lanes(|transducer| words[device][transducer]).map(|lane| {
                        instruction::ConfigFociTransducers {
                            block: block as u8,
                            positions: lane[block],
                        }
                    })
                })
            })
            .collect())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct WritePatternFoci<'a> {
    pub bank: Bank,
    pub index: usize,
    pub points: &'a [ControlPoints],
}

impl WritePatternFoci<'_> {
    pub(super) fn frames(&self, _geometry: &Geometry) -> Result<Vec<Payload>, PayloadError> {
        check_samples(
            self.index,
            self.points.len(),
            usize::from(PATTERN_MAX_SAMPLES),
        )?;
        let samples_per_frame =
            instruction::WritePatternFoci::MAX_FOCUS_WORDS / num_foci(self.points)?;
        self.points
            .chunks(samples_per_frame)
            .enumerate()
            .map(|(chunk, samples)| {
                let mut words = Vec::with_capacity(instruction::WritePatternFoci::MAX_FOCUS_WORDS);
                for sample in samples {
                    words.extend(encode_sample(sample)?);
                }
                Ok(broadcast(instruction::WritePatternFoci::new(
                    self.bank as u8,
                    (self.index + chunk * samples_per_frame) as u16,
                    samples.len() as u8,
                    &words,
                )))
            })
            .collect()
    }
}

fn encode_sample(sample: &ControlPoints) -> Result<Vec<FocusWord>, PayloadError> {
    let reference = sample.points[0].phase_offset;
    sample
        .points
        .iter()
        .enumerate()
        .map(|(i, focus)| {
            let trailer = if i == 0 {
                sample.intensity.0
            } else {
                (focus.phase_offset - reference).0
            };
            Ok(FocusWord::new(quantize(focus.point)?, trailer))
        })
        .collect()
}

fn num_foci(points: &[ControlPoints]) -> Result<usize, PayloadError> {
    let num_foci = points.first().map_or(0, |sample| sample.points.len());
    if !(1..=MAX_FOCI).contains(&num_foci) {
        return Err(PayloadError::NumFociOutOfRange { num_foci });
    }
    match points.iter().position(|s| s.points.len() != num_foci) {
        Some(index) => Err(PayloadError::NumFociMismatch {
            index,
            expected: num_foci,
            got: points[index].points.len(),
        }),
        None => Ok(num_foci),
    }
}

fn quantize(point: Point3<f32>) -> Result<[i32; 3], PayloadError> {
    let mut coords = [0; 3];
    for (coord, &mm) in coords.iter_mut().zip(point.iter()) {
        let units = (mm / instruction::ConfigFociPattern::COORD_LSB_MM).round();
        if units.is_nan() || units.abs() > FocusWord::COORD_LIMIT as f32 {
            return Err(PayloadError::CoordOutOfRange { mm });
        }
        *coord = units as i32;
    }
    Ok(coords)
}

impl_command!(
    ConfigFociPattern,
    ConfigFociTransducers,
    WritePatternFoci<'_>
);

#[derive(Clone, Copy, Debug)]
pub struct FociStm<'a> {
    pub bank: Bank,
    pub config: SamplingConfig,
    pub points: &'a [ControlPoints],
    pub sound_speed: Velocity,
    pub loop_behavior: LoopBehavior,
    pub transition_mode: TransitionMode,
}

impl<'a> FociStm<'a> {
    #[must_use]
    pub const fn new(config: SamplingConfig, points: &'a [ControlPoints]) -> Self {
        Self {
            bank: Bank::B0,
            config,
            points,
            sound_speed: DEFAULT_SOUND_SPEED,
            loop_behavior: LoopBehavior::Infinite,
            transition_mode: TransitionMode::Immediate,
        }
    }
}

impl Command for FociStm<'_> {
    type Output = ();

    async fn run(self, c: &Controller) -> Result<(), Error> {
        let bank = self.bank;
        let geometry = c.geometry();
        let frames = WritePatternFoci {
            bank,
            index: 0,
            points: self.points,
        }
        .frames(geometry)?;
        let foci = ConfigFociPattern::for_points(geometry, self.points, self.sound_speed)?;
        c.send(foci).await?;
        c.send_frames(frames).await?;
        c.send(ConfigPattern {
            bank,
            config: self.config,
            size: self.points.len(),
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
