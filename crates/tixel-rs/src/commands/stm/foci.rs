use tixel_protocol::{FOCUS_LSB_MM, coord_shift_for};
use tixel_rs_core::common::Velocity;
use tixel_rs_core::geometry::Geometry;
use tixel_rs_core::params::EMISSION_MAX_INDICES;
use tixel_rs_core::value::{
    ControlPoints, LoopBehavior, PatternBank, SamplingConfig, TransitionMode,
};

use crate::commands::Command;
use crate::commands::operation::{
    ActivatePatternBank, ConfigFociPattern, ConfigPattern, WriteFociBuffer, num_foci, quantize,
};
use crate::datagram::Expansion;
use crate::error::{Error, PayloadError};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FociStmOption {
    pub bank: PatternBank,
    pub sound_speed: Velocity,
    pub loop_behavior: LoopBehavior,
    pub transition_mode: TransitionMode,
}

impl Default for FociStmOption {
    fn default() -> Self {
        Self {
            bank: PatternBank::B0,
            sound_speed: Velocity::from_m_s(340.0),
            loop_behavior: LoopBehavior::Infinite,
            transition_mode: TransitionMode::Immediate,
        }
    }
}

#[derive(Clone, Debug)]
pub struct FociStm<'a> {
    pub config: SamplingConfig,
    pub points: &'a [ControlPoints],
    pub option: FociStmOption,
}

impl<'a> FociStm<'a> {
    #[must_use]
    pub const fn new(
        config: SamplingConfig,
        points: &'a [ControlPoints],
        option: FociStmOption,
    ) -> Self {
        Self {
            config,
            points,
            option,
        }
    }
}

impl Command for FociStm<'_> {
    fn expand(self, expansion: &mut Expansion<'_>) -> Result<(), Error> {
        let size = self.points.len();
        let num_foci = num_foci(self.points)?;
        if size > EMISSION_MAX_INDICES {
            return Err(PayloadError::PatternSizeOutOfRange { size }.into());
        }
        let span = axis_span_units(expansion.geometry(), self.points)?;
        let Some(coord_shift) = coord_shift_for(span) else {
            return Err(PayloadError::FociOutOfRange {
                max_axis_delta_mm: units_to_mm(span),
            }
            .into());
        };
        let bank = self.option.bank;
        expansion
            .push(ConfigFociPattern {
                num_foci,
                coord_shift,
                sound_speed: self.option.sound_speed,
            })?
            .push(WriteFociBuffer {
                bank,
                start_index: 0,
                points: self.points,
            })?
            .push(ConfigPattern {
                bank,
                config: self.config,
                size,
                loop_behavior: self.option.loop_behavior,
            })?
            .push(ActivatePatternBank {
                bank,
                transition_mode: self.option.transition_mode,
            })?;
        Ok(())
    }
}

fn axis_span_units(geometry: &Geometry, points: &[ControlPoints]) -> Result<u32, PayloadError> {
    let mut transducer = Span::EMPTY;
    for device in geometry {
        for position in device.positions() {
            transducer.add(position.x, position.y, position.z)?;
        }
    }
    let mut focus = Span::EMPTY;
    for sample in points {
        for p in &sample.points {
            focus.add(p.point.x, p.point.y, p.point.z)?;
        }
    }
    Ok(transducer.max_delta(&focus))
}

struct Span {
    min: [i32; 3],
    max: [i32; 3],
}

impl Span {
    const EMPTY: Self = Self {
        min: [i32::MAX; 3],
        max: [i32::MIN; 3],
    };

    fn add(&mut self, x: f32, y: f32, z: f32) -> Result<(), PayloadError> {
        for (axis, mm) in [x, y, z].into_iter().enumerate() {
            let units = quantize(mm).map_err(|_| PayloadError::FociCoordOutOfRange { mm })?;
            self.min[axis] = self.min[axis].min(units);
            self.max[axis] = self.max[axis].max(units);
        }
        Ok(())
    }

    fn max_delta(&self, other: &Self) -> u32 {
        (0..3)
            .map(|axis| {
                let forward = other.max[axis].saturating_sub(self.min[axis]);
                let backward = self.max[axis].saturating_sub(other.min[axis]);
                forward.max(backward).max(0).unsigned_abs()
            })
            .max()
            .unwrap_or(0)
    }
}

fn units_to_mm(units: u32) -> u32 {
    tixel_rs_core::nalgebra::ComplexField::ceil(f64::from(units) * f64::from(FOCUS_LSB_MM)) as u32
}
