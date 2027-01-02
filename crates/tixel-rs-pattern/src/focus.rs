use core::f32::consts::PI;

use tixel_rs_core::common::{Angle, Length};
use tixel_rs_core::geometry::{Geometry, Point3, Vector3};
use tixel_rs_core::units::rad;
use tixel_rs_core::value::Phase;

use crate::each::fill_each_transducer;

#[inline]
pub(crate) fn propagation_phase(distance_mm: f32, wavelength: Length) -> Angle {
    -distance_mm / wavelength.mm() * 2.0 * PI * rad
}

#[inline]
pub(crate) fn focus_phase(offset: Vector3<f32>, wavelength: Length) -> Angle {
    propagation_phase(offset.norm(), wavelength)
}

#[must_use]
#[inline]
pub fn focus_transducer(position: Point3<f32>, target: Point3<f32>, wavelength: Length) -> Phase {
    Phase::from(focus_phase(position - target, wavelength))
}

pub fn focus(geometry: &Geometry, target: Point3<f32>, wavelength: Length, dst: &mut [Vec<Phase>]) {
    fill_each_transducer(geometry, dst, |pos| {
        focus_transducer(pos, target, wavelength)
    });
}
