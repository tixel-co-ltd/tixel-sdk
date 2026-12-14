use std::f32::consts::PI;
use std::time::Duration;

use rayon::prelude::*;
use tixel_rs::Velocity;
use tixel_rs::common::ULTRASOUND_PERIOD;
use tixel_rs::params::ULTRASOUND_FREQ_HZ;
use tixel_rs::value::Phase;

use crate::error::EmulatorError;
use crate::range::Range;
use crate::raw::{RawColumn, RawFrame};
use crate::record::{Record, ULTRASOUND_PERIOD_COUNT};
use crate::sound_field::{SoundFieldOption, distances, num_frames, observe_points};

use tixel_rs_pattern_holo::P0;

#[derive(Debug, Clone)]
pub struct RmsRecordOption {
    pub sound_speed: Velocity,
}

impl Default for RmsRecordOption {
    fn default() -> Self {
        Self {
            sound_speed: Velocity::from_m_s(340.0),
        }
    }
}

pub struct Rms {
    wavenumber: f32,
    x: Vec<f32>,
    y: Vec<f32>,
    z: Vec<f32>,
    dists: Vec<Vec<f32>>,
    sources: Vec<RmsSource>,
    cursor: usize,
    max_frame: usize,
}

impl<'a> SoundFieldOption<'a> for RmsRecordOption {
    type Output = Rms;

    fn sound_field(
        self,
        record: &'a Record,
        range: impl Range,
    ) -> Result<Self::Output, EmulatorError> {
        range.validate()?;
        let (x, y, z): (Vec<f32>, Vec<f32>, Vec<f32>) = range.points().collect();
        let positions = record.transducer_positions();
        let sources: Vec<RmsSource> = record
            .records
            .iter()
            .map(|tr| RmsSource {
                amp: tr
                    .pulse_width
                    .iter()
                    .map(|&w| P0 * (PI * f32::from(w) / ULTRASOUND_PERIOD_COUNT as f32).sin())
                    .collect(),
                phase: tr.phase.iter().map(|&p| Phase(p).rad()).collect(),
            })
            .collect();

        let dists = distances(&x, &y, &z, &positions);

        Ok(Rms {
            wavenumber: 2.0 * PI * ULTRASOUND_FREQ_HZ as f32 / self.sound_speed.mm_s(),
            x,
            y,
            z,
            dists,
            sources,
            cursor: 0,
            max_frame: record.num_samples(),
        })
    }
}

impl Rms {
    pub fn next(&mut self, duration: Duration) -> Result<RawFrame, EmulatorError> {
        let num_frames = self.frames_within(duration)?;
        let rows = self.x.len();
        let columns = (0..num_frames)
            .map(|i| {
                let frame = self.cursor + i;
                let t = (frame as u32 * ULTRASOUND_PERIOD).as_nanos() as u64;
                let rms = self.rms_at(frame);
                (format!("rms[Pa]@{t}[ns]"), RawColumn::F32(rms))
            })
            .collect();
        self.cursor += num_frames;
        Ok(RawFrame { rows, columns })
    }

    pub fn skip(&mut self, duration: Duration) -> Result<&mut Self, EmulatorError> {
        let num_frames = self.frames_within(duration)?;
        self.cursor += num_frames;
        Ok(self)
    }

    #[must_use]
    pub fn observe_points(&self) -> RawFrame {
        observe_points(&self.x, &self.y, &self.z)
    }

    fn frames_within(&self, duration: Duration) -> Result<usize, EmulatorError> {
        let num_frames = num_frames(duration)?;
        if self.cursor.saturating_add(num_frames) > self.max_frame {
            return Err(EmulatorError::NotRecorded);
        }
        Ok(num_frames)
    }

    fn rms_at(&self, frame: usize) -> Vec<f32> {
        self.dists
            .par_iter()
            .map(|d| {
                let (re, im) = d.iter().zip(self.sources.iter()).fold(
                    (0.0f32, 0.0f32),
                    |(re, im), (dist, src)| {
                        let r = src.amp[frame] / dist;
                        let theta = self.wavenumber * dist + src.phase[frame];
                        (re + r * theta.cos(), im + r * theta.sin())
                    },
                );
                (re * re + im * im).sqrt()
            })
            .collect()
    }
}

struct RmsSource {
    amp: Vec<f32>,
    phase: Vec<f32>,
}
