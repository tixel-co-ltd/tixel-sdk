mod amp;
mod amplitude_target;
mod backend;
mod combinatorial;
mod constraint;
mod directivity;
mod error;
mod linear_synthesis;
mod propagation;
#[cfg(test)]
mod test_utils;

pub use nalgebra;

pub use amp::{Amplitude, Pa, dB, kPa};
pub use amplitude_target::AmplitudeTarget;
pub use backend::{LinAlgBackend, NalgebraBackend};
pub use combinatorial::{GreedyOption, abs_objective_func, greedy};
pub use constraint::IntensityConstraint;
pub use directivity::Directivity;
pub use error::HoloError;
pub use linear_synthesis::{GsOption, GspatOption, NaiveOption, gs, gspat, naive};
pub use propagation::P0;

#[cfg(test)]
mod tests {
    use tixel_rs_core::geometry::{Geometry, Point3, Tixel, TransducerMask, Vector3};
    use tixel_rs_core::value::{Emission, Intensity, Phase};

    use super::*;
    use crate::test_utils::{ALGORITHMS, geometry, slot, wavelength};

    fn focus_target(geometry: &Geometry) -> Point3<f32> {
        geometry.center() + Vector3::new(0.0, 0.0, 150.0)
    }

    fn assert_matches_focus(emissions: &[Vec<Emission>], geometry: &Geometry, target: Point3<f32>) {
        let mut expected = geometry.pattern_buffer();
        tixel_rs_pattern::focus(
            geometry,
            target,
            wavelength(),
            &tixel_rs_pattern::FocusOption::default(),
            &mut expected,
        );

        for (a, b) in emissions[0].iter().zip(expected[0].iter()) {
            let diff = a.phase.0.wrapping_sub(b.phase.0);
            let diff = diff.min(0u8.wrapping_sub(diff));
            assert!(diff <= 1, "phase mismatch: {a:?} vs {b:?}");
        }
    }

    fn single_focus(geometry: &Geometry) -> [AmplitudeTarget; 1] {
        [AmplitudeTarget {
            point: focus_target(geometry),
            amplitude: 5e3 * Pa,
        }]
    }

    #[test]
    fn empty_foci_is_error() {
        let geometry = geometry(1);
        let mut dst = slot(&geometry);
        assert_eq!(
            naive(
                &NalgebraBackend,
                &geometry,
                &[],
                wavelength(),
                &NaiveOption::default(),
                &mut dst,
            ),
            Err(HoloError::NoFoci)
        );
    }

    #[test]
    fn every_device_gets_an_output() {
        let geometry = geometry(2);
        let mut dst = slot(&geometry);
        naive(
            &NalgebraBackend,
            &geometry,
            &single_focus(&geometry),
            wavelength(),
            &NaiveOption::default(),
            &mut dst,
        )
        .unwrap();
        assert_eq!(dst.len(), geometry.num_devices());
        assert!(
            dst.iter()
                .all(|slot| slot.iter().any(|e| e.intensity != Intensity::MIN))
        );
    }

    #[test]
    fn naive_single_focus_phases_match_focus_pattern() {
        let geometry = geometry(1);
        let mut dst = slot(&geometry);
        naive(
            &NalgebraBackend,
            &geometry,
            &single_focus(&geometry),
            wavelength(),
            &NaiveOption {
                directivity: Directivity::Sphere,
                ..Default::default()
            },
            &mut dst,
        )
        .unwrap();
        assert_matches_focus(&dst, &geometry, focus_target(&geometry));
    }

    #[test]
    fn gspat_single_focus_phases_match_focus_pattern() {
        let geometry = geometry(1);
        let mut dst = slot(&geometry);
        gspat(
            &NalgebraBackend,
            &geometry,
            &single_focus(&geometry),
            wavelength(),
            &GspatOption::default(),
            &mut dst,
        )
        .unwrap();
        assert_matches_focus(&dst, &geometry, focus_target(&geometry));
    }

    #[test]
    fn all_algorithms_focus_on_target() {
        let geometry = geometry(1);
        let foci = single_focus(&geometry);
        for (name, single) in ALGORITHMS {
            let mut dst = slot(&geometry);
            single(&geometry, &foci, TransducerMask::AllEnabled, &mut dst).unwrap();
            assert!(
                dst[0].iter().any(|e| e.intensity != Intensity::MIN),
                "{name}"
            );
            assert!(dst[0].iter().any(|e| e.phase != dst[0][0].phase), "{name}");
        }
    }

    #[test]
    fn masked_transducers_are_null() {
        let geometry = geometry(1);
        let mut enabled = vec![vec![true; Tixel::NUM_TRANSDUCERS]; 1];
        for (t, slot) in enabled[0].iter_mut().enumerate() {
            *slot = t % 2 == 0;
        }

        let mut dst = slot(&geometry);
        naive(
            &NalgebraBackend,
            &geometry,
            &single_focus(&geometry),
            wavelength(),
            &NaiveOption {
                constraint: IntensityConstraint::Multiply(1.0),
                directivity: Directivity::Sphere,
                mask: TransducerMask::Masked(&enabled),
            },
            &mut dst,
        )
        .unwrap();

        assert_eq!(
            dst[0].iter().map(|e| e.intensity).max(),
            Some(Intensity::MAX)
        );
        for (t, e) in dst[0].iter().enumerate() {
            if t % 2 == 0 {
                assert_ne!(e.intensity, Intensity::MIN, "enabled transducer {t}");
            } else {
                assert_eq!(
                    e.phase,
                    Phase::ZERO,
                    "disabled transducer {t} must be silent"
                );
                assert_eq!(*e, Emission::NULL, "disabled transducer {t} must be silent");
            }
        }
    }
}
