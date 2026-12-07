use alloc::{vec, vec::Vec};

use super::{Intensity, Phase};
use crate::geometry::Point3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ControlPoint {
    pub point: Point3<f32>,
    pub phase_offset: Phase,
}

impl ControlPoint {
    #[must_use]
    pub const fn new(point: Point3<f32>, phase_offset: Phase) -> Self {
        Self {
            point,
            phase_offset,
        }
    }
}

impl From<Point3<f32>> for ControlPoint {
    fn from(point: Point3<f32>) -> Self {
        Self {
            point,
            phase_offset: Phase::ZERO,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ControlPoints {
    pub points: Vec<ControlPoint>,
    pub intensity: Intensity,
}

impl ControlPoints {
    #[must_use]
    pub fn new(points: impl Into<Vec<ControlPoint>>, intensity: Intensity) -> Self {
        Self {
            points: points.into(),
            intensity,
        }
    }
}

impl From<Point3<f32>> for ControlPoints {
    fn from(point: Point3<f32>) -> Self {
        Self::from(ControlPoint::from(point))
    }
}

impl From<ControlPoint> for ControlPoints {
    fn from(point: ControlPoint) -> Self {
        Self {
            points: vec![point],
            intensity: Intensity::MAX,
        }
    }
}

impl<const N: usize> From<[Point3<f32>; N]> for ControlPoints {
    fn from(points: [Point3<f32>; N]) -> Self {
        Self {
            points: points.map(ControlPoint::from).into(),
            intensity: Intensity::MAX,
        }
    }
}
