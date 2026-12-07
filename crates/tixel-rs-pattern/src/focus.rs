use core::f32::consts::PI;

use tixel_rs_core::common::units::rad;
use tixel_rs_core::common::{Angle, Length};
use tixel_rs_core::geometry::{Geometry, Point3, Vector3};
use tixel_rs_core::value::{Emission, Intensity, Phase};

use crate::each::fill_each_transducer;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FocusOption {
    pub intensity: Intensity,
    pub phase_offset: Phase,
}

impl Default for FocusOption {
    fn default() -> Self {
        Self {
            intensity: Intensity::MAX,
            phase_offset: Phase::ZERO,
        }
    }
}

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
pub fn focus_transducer(
    position: Point3<f32>,
    target: Point3<f32>,
    wavelength: Length,
    option: &FocusOption,
) -> Emission {
    Emission {
        phase: Phase::from(focus_phase(position - target, wavelength)) + option.phase_offset,
        intensity: option.intensity,
    }
}

pub fn focus(
    geometry: &Geometry,
    target: Point3<f32>,
    wavelength: Length,
    option: &FocusOption,
    dst: &mut [Vec<Emission>],
) {
    fill_each_transducer(geometry, dst, |e, pos| {
        *e = focus_transducer(pos, target, wavelength, option);
    });
}

#[cfg(test)]
mod tests {
    use tixel_rs_core::geometry::{Device, Tixel, UnitQuaternion};
    use tixel_rs_core::units::mm;

    use super::*;

    #[test]
    fn focus_transducer_phase_wraps_per_wavelength() {
        let dev: Device = Tixel::default().into();
        let lambda = 8.5 * mm;

        let e = focus_transducer(
            dev.position(0),
            Point3::new(0.0, 0.0, 2.0 * lambda.mm()),
            lambda,
            &FocusOption::default(),
        );
        assert_eq!(e.phase, Phase(0));
        assert_eq!(e.intensity, Intensity(0xFF));

        let e = focus_transducer(
            dev.position(0),
            Point3::new(0.0, 0.0, 2.25 * lambda.mm()),
            lambda,
            &FocusOption {
                intensity: Intensity(0x80),
                phase_offset: Phase::ZERO,
            },
        );
        assert_eq!(e.phase, Phase(192));
        assert_eq!(e.intensity, Intensity(0x80));
    }

    #[test]
    fn focus_phase_offset_is_applied() {
        let dev: Device = Tixel::default().into();
        let lambda = 8.5 * mm;
        let target = Point3::new(10.0, 20.0, 150.0);
        let offset = Phase(0x25);

        let base = focus_transducer(dev.position(0), target, lambda, &FocusOption::default());
        let shifted = focus_transducer(
            dev.position(0),
            target,
            lambda,
            &FocusOption {
                intensity: Intensity::MAX,
                phase_offset: offset,
            },
        );
        assert_eq!(shifted.phase, base.phase + offset);
    }

    #[test]
    fn geometry_level_matches_transducer_level() {
        let geo = Geometry::new(vec![
            Tixel::default(),
            Tixel::new(Point3::new(200.0, 0.0, 0.0), UnitQuaternion::identity()),
        ]);
        let target = Point3::new(100.0, 66.0, 150.0);
        let lambda = 8.5 * mm;
        let option = FocusOption::default();

        let mut emissions = geo.pattern_buffer();
        focus(&geo, target, lambda, &option, &mut emissions);
        assert_eq!(emissions.len(), 2);
        for (actual, dev) in emissions.iter().zip(&geo) {
            let expected: Vec<_> = dev
                .positions()
                .iter()
                .map(|&pos| focus_transducer(pos, target, lambda, &option))
                .collect();
            assert_eq!(*actual, expected);
        }
    }
}
