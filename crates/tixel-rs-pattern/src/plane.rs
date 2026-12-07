use core::f32::consts::PI;

use crate::each::fill_each_transducer;
use tixel_rs_core::common::Length;
use tixel_rs_core::common::units::rad;
use tixel_rs_core::geometry::{Geometry, Point3, UnitVector3};
use tixel_rs_core::value::{Emission, Intensity, Phase};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlaneOption {
    pub intensity: Intensity,
    pub phase_offset: Phase,
}

impl Default for PlaneOption {
    fn default() -> Self {
        Self {
            intensity: Intensity::MAX,
            phase_offset: Phase::ZERO,
        }
    }
}

#[must_use]
pub fn plane_transducer(
    position: Point3<f32>,
    direction: UnitVector3<f32>,
    wavelength: Length,
    option: &PlaneOption,
) -> Emission {
    Emission {
        phase: Phase::from(-direction.dot(&position.coords) / wavelength.mm() * 2.0 * PI * rad)
            + option.phase_offset,
        intensity: option.intensity,
    }
}

pub fn plane(
    geometry: &Geometry,
    direction: UnitVector3<f32>,
    wavelength: Length,
    option: &PlaneOption,
    dst: &mut [Vec<Emission>],
) {
    fill_each_transducer(geometry, dst, |e, pos| {
        *e = plane_transducer(pos, direction, wavelength, option);
    });
}

#[cfg(test)]
mod tests {
    use tixel_rs_core::geometry::{Device, Tixel, Vector3};
    use tixel_rs_core::units::mm;

    use super::*;

    #[test]
    fn plane_phase_matches_dot_product() {
        let dev: Device = Tixel::default().into();
        let lambda = 8.5 * mm;
        let dir = UnitVector3::new_normalize(Vector3::new(0.0, 0.0, 1.0));

        for &pos in dev.positions() {
            let e = plane_transducer(pos, dir, lambda, &PlaneOption::default());
            let expected =
                Phase::from(-dir.dot(&pos.coords) / lambda.mm() * 2.0 * PI * rad) + Phase::ZERO;
            assert_eq!(e.phase, expected);
            assert_eq!(e.intensity, Intensity::MAX);
        }
    }

    #[test]
    fn geometry_level_matches_transducer_level() {
        let geo = Geometry::new(vec![Tixel::default()]);
        let lambda = 8.5 * mm;
        let dir = UnitVector3::new_normalize(Vector3::new(0.0, 1.0, 1.0));
        let option = PlaneOption::default();

        let mut emissions = geo.pattern_buffer();
        plane(&geo, dir, lambda, &option, &mut emissions);
        for (actual, dev) in emissions.iter().zip(&geo) {
            let expected: Vec<_> = dev
                .positions()
                .iter()
                .map(|&pos| plane_transducer(pos, dir, lambda, &option))
                .collect();
            assert_eq!(*actual, expected);
        }
    }
}
