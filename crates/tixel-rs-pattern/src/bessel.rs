use core::f32::consts::PI;

use crate::each::fill_each_transducer;
use tixel_rs_core::common::units::rad;
use tixel_rs_core::common::{Angle, Length};
use tixel_rs_core::geometry::{Geometry, Point3, UnitQuaternion, UnitVector3, Vector3};
use tixel_rs_core::value::{Emission, Intensity, Phase};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BesselOption {
    pub intensity: Intensity,
    pub phase_offset: Phase,
}

impl Default for BesselOption {
    fn default() -> Self {
        Self {
            intensity: Intensity::MAX,
            phase_offset: Phase::ZERO,
        }
    }
}

fn rotation(dir: UnitVector3<f32>) -> UnitQuaternion<f32> {
    let v = Vector3::new(dir.y, -dir.x, 0.0);
    let theta_v = v.norm().asin();
    v.try_normalize(1.0e-6)
        .map_or_else(UnitQuaternion::identity, |v| {
            UnitQuaternion::new(v * -theta_v)
        })
}

fn bessel_phase(
    position: Point3<f32>,
    apex: Point3<f32>,
    rot: &UnitQuaternion<f32>,
    theta: Angle,
    wavelength: Length,
) -> Phase {
    let r = rot * (position - apex);
    let dist = theta.rad().cos() * r.xy().norm() - theta.rad().sin() * r.z;
    Phase::from(-dist / wavelength.mm() * 2.0 * PI * rad)
}

#[must_use]
pub fn bessel_transducer(
    position: Point3<f32>,
    apex: Point3<f32>,
    direction: UnitVector3<f32>,
    theta: Angle,
    wavelength: Length,
    option: &BesselOption,
) -> Emission {
    let rot = rotation(direction);
    Emission {
        phase: bessel_phase(position, apex, &rot, theta, wavelength) + option.phase_offset,
        intensity: option.intensity,
    }
}

pub fn bessel(
    geometry: &Geometry,
    apex: Point3<f32>,
    direction: UnitVector3<f32>,
    theta: Angle,
    wavelength: Length,
    option: &BesselOption,
    dst: &mut [Vec<Emission>],
) {
    let rot = rotation(direction);
    fill_each_transducer(geometry, dst, |e, pos| {
        *e = Emission {
            phase: bessel_phase(pos, apex, &rot, theta, wavelength) + option.phase_offset,
            intensity: option.intensity,
        };
    });
}

#[cfg(test)]
mod tests {
    use tixel_rs_core::geometry::{Device, Tixel};
    use tixel_rs_core::units::{deg, mm};

    use super::*;

    #[test]
    fn bessel_along_z_matches_axicon_formula() {
        let dev: Device = Tixel::default().into();
        let lambda = 8.5 * mm;
        let apex = Point3::new(90.0, 70.0, 0.0);
        let theta = 13.0 * deg;
        let option = BesselOption::default();

        for &pos in dev.positions() {
            let e = bessel_transducer(pos, apex, Vector3::z_axis(), theta, lambda, &option);
            let r = pos - apex;
            let dist = theta.rad().cos() * r.xy().norm() - theta.rad().sin() * r.z;
            let expected = Phase::from(-dist / lambda.mm() * 2.0 * PI * rad);
            assert_eq!(e.phase, expected);
        }
    }

    #[test]
    fn geometry_level_matches_transducer_level() {
        let geo = Geometry::new(vec![Tixel::default()]);
        let lambda = 8.5 * mm;
        let apex = Point3::new(90.0, 70.0, 0.0);
        let dir = UnitVector3::new_normalize(Vector3::new(0.2, 0.1, 1.0));
        let theta = 20.0 * deg;
        let option = BesselOption::default();

        let mut emissions = geo.pattern_buffer();
        bessel(&geo, apex, dir, theta, lambda, &option, &mut emissions);
        for (actual, dev) in emissions.iter().zip(&geo) {
            let expected: Vec<_> = dev
                .positions()
                .iter()
                .map(|&pos| bessel_transducer(pos, apex, dir, theta, lambda, &option))
                .collect();
            assert_eq!(*actual, expected);
        }
    }
}
