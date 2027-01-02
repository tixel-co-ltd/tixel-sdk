use tixel_rs_core::common::{Angle, Length};
use tixel_rs_core::geometry::{Geometry, Point3, UnitVector3};
use tixel_rs_core::value::Phase;

use crate::each::fill_each_transducer;
use crate::focus::propagation_phase;

#[inline]
fn bessel_phase(
    position: Point3<f32>,
    apex: Point3<f32>,
    direction: UnitVector3<f32>,
    (sin, cos): (f32, f32),
    wavelength: Length,
) -> Phase {
    let r = position - apex;
    let z = direction.dot(&r);
    let rho = (r - direction.into_inner() * z).norm();
    let dist = cos * rho - sin * z;
    Phase::from(propagation_phase(dist, wavelength))
}

#[must_use]
#[inline]
pub fn bessel_transducer(
    position: Point3<f32>,
    apex: Point3<f32>,
    direction: UnitVector3<f32>,
    theta: Angle,
    wavelength: Length,
) -> Phase {
    bessel_phase(position, apex, direction, theta.rad().sin_cos(), wavelength)
}

pub fn bessel(
    geometry: &Geometry,
    apex: Point3<f32>,
    direction: UnitVector3<f32>,
    theta: Angle,
    wavelength: Length,
    dst: &mut [Vec<Phase>],
) {
    let sin_cos = theta.rad().sin_cos();
    fill_each_transducer(geometry, dst, |pos| {
        bessel_phase(pos, apex, direction, sin_cos, wavelength)
    });
}
