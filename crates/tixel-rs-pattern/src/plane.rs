use tixel_rs_core::common::Length;
use tixel_rs_core::geometry::{Geometry, Point3, UnitVector3};
use tixel_rs_core::value::Phase;

use crate::each::fill_each_transducer;
use crate::focus::propagation_phase;

#[must_use]
#[inline]
pub fn plane_transducer(
    position: Point3<f32>,
    direction: UnitVector3<f32>,
    wavelength: Length,
) -> Phase {
    Phase::from(propagation_phase(
        direction.dot(&position.coords),
        wavelength,
    ))
}

pub fn plane(
    geometry: &Geometry,
    direction: UnitVector3<f32>,
    wavelength: Length,
    dst: &mut [Vec<Phase>],
) {
    fill_each_transducer(geometry, dst, |pos| {
        plane_transducer(pos, direction, wavelength)
    });
}
