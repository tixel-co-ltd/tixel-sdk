use core::f32::consts::PI;
use core::num::NonZeroU8;

use nalgebra::Complex;

use tixel_rs_core::common::Length;
use tixel_rs_core::geometry::Geometry;
use tixel_rs_core::value::{Emission, Intensity, Phase};

use crate::amp::Amplitude;
use crate::amplitude_target::AmplitudeTarget;
use crate::directivity::Directivity;
use crate::error::HoloError;
use crate::propagation::{
    phase_of, propagate, reject_focus_on_transducer, validate_dst_len, wavenumber,
};

#[must_use]
pub fn abs_objective_func(c: Complex<f32>, a: Amplitude) -> f32 {
    (a.pascal() - c.norm()).abs()
}

#[derive(Debug, Clone)]
pub struct GreedyOption {
    pub phase_quantization_levels: NonZeroU8,
    pub directivity: Directivity,
    pub objective_func: fn(Complex<f32>, Amplitude) -> f32,
}

impl Default for GreedyOption {
    fn default() -> Self {
        Self {
            phase_quantization_levels: NonZeroU8::new(16).unwrap(),
            directivity: Directivity::Sphere,
            objective_func: abs_objective_func,
        }
    }
}

#[allow(clippy::many_single_char_names)]
pub fn greedy(
    geometry: &Geometry,
    foci: &[AmplitudeTarget],
    wavelength: Length,
    order: &[usize],
    option: &GreedyOption,
    dst: &mut [Vec<Emission>],
) -> Result<(), HoloError> {
    if foci.is_empty() {
        return Err(HoloError::NoFoci);
    }
    validate_dst_len(dst, geometry)?;

    let k = wavenumber(wavelength);
    let m = foci.len();
    let levels = option.phase_quantization_levels.get();

    let phase_candidates: Vec<Complex<f32>> = (0..levels)
        .map(|i| Complex::new(0.0, 2.0 * PI * f32::from(i) / f32::from(levels)).exp())
        .collect();

    let mut device_offsets = Vec::with_capacity(geometry.num_devices());
    let mut device_directions = Vec::with_capacity(geometry.num_devices());
    let mut offset = 0;
    for (dev, slot) in geometry.iter().zip(dst.iter_mut()) {
        device_offsets.push(offset);
        device_directions.push(dev.axial_direction());
        offset += dev.num_transducers();
        for e in slot.iter_mut() {
            e.phase = Phase::ZERO;
        }
    }

    let num_transducers = offset;
    let mut cache = vec![Complex::new(0.0, 0.0); m];
    let mut tmp = vec![Complex::new(0.0, 0.0); m];

    for &index in order {
        if index >= num_transducers {
            return Err(HoloError::OrderIndexOutOfRange {
                index,
                num_transducers,
            });
        }
        let d = device_offsets.partition_point(|&start| start <= index) - 1;
        let t = index - device_offsets[d];
        let intensity = dst[d][t].intensity;
        if intensity == Intensity::MIN {
            continue;
        }
        let pos = geometry[d].positions()[t];
        reject_focus_on_transducer(foci, d, t, pos)?;
        let dir = device_directions[d];
        let amp = f32::from(intensity.0) / f32::from(Intensity::MAX.0);
        for (r, f) in tmp.iter_mut().zip(foci) {
            *r = propagate(pos, dir, f.point, k, option.directivity) * amp;
        }

        let mut best_phase = Complex::new(0.0, 0.0);
        let mut best_value = f32::INFINITY;
        for &phase in &phase_candidates {
            let value = cache
                .iter()
                .zip(foci)
                .zip(&tmp)
                .fold(0.0, |acc, ((c, f), trans)| {
                    acc + (option.objective_func)(trans * phase + c, f.amplitude)
                });
            if value < best_value {
                best_value = value;
                best_phase = phase;
            }
        }

        for (c, trans) in cache.iter_mut().zip(&tmp) {
            *c += trans * best_phase;
        }

        dst[d][t].phase = phase_of(best_phase);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use tixel_rs_core::geometry::{Point3, Tixel, Vector3};

    use super::*;
    use crate::Pa;
    use crate::test_utils::{geometry, wavelength};

    fn single_focus() -> [AmplitudeTarget; 1] {
        [AmplitudeTarget {
            point: Point3::origin() + Vector3::new(0.0, 0.0, 150.0),
            amplitude: 5e3 * Pa,
        }]
    }

    fn ascending(geometry: &Geometry) -> Vec<usize> {
        (0..geometry.num_transducers()).collect()
    }

    fn uniform(geometry: &Geometry, intensity: Intensity) -> Vec<Vec<Emission>> {
        let mut emissions = geometry.pattern_buffer();
        for slot in &mut emissions {
            slot.fill(Emission {
                phase: Phase::ZERO,
                intensity,
            });
        }
        emissions
    }

    fn field_at(
        geometry: &Geometry,
        target: Point3<f32>,
        emissions: &[Vec<Emission>],
    ) -> Complex<f32> {
        let k = wavenumber(wavelength());
        geometry
            .iter()
            .enumerate()
            .flat_map(|(d, dev)| (0..dev.num_transducers()).map(move |t| (d, dev, t)))
            .map(|(d, dev, t)| {
                let e = emissions[d][t];
                let amp = f32::from(e.intensity.0) / f32::from(Intensity::MAX.0);
                let rad = f32::from(e.phase.0) / 256.0 * 2.0 * PI;
                propagate(
                    dev.positions()[t],
                    dev.axial_direction(),
                    target,
                    k,
                    Directivity::Sphere,
                ) * amp
                    * Complex::new(0.0, rad).exp()
            })
            .sum()
    }

    fn run(
        geometry: &Geometry,
        foci: &[AmplitudeTarget],
        order: &[usize],
        dst: &mut [Vec<Emission>],
    ) -> Result<(), HoloError> {
        greedy(
            geometry,
            foci,
            wavelength(),
            order,
            &GreedyOption::default(),
            dst,
        )
    }

    #[test]
    fn empty_foci_is_error() {
        let geometry = geometry(1);
        let mut dst = uniform(&geometry, Intensity::MAX);
        assert_eq!(
            run(&geometry, &[], &ascending(&geometry), &mut dst),
            Err(HoloError::NoFoci)
        );
    }

    #[test]
    fn a_dst_that_does_not_match_the_geometry_is_an_error_not_a_panic() {
        let geometry = geometry(2);
        let mut dst = vec![vec![Emission::default(); Tixel::NUM_TRANSDUCERS]];
        assert_eq!(
            run(&geometry, &single_focus(), &ascending(&geometry), &mut dst),
            Err(HoloError::DstDeviceCountMismatch {
                got: 1,
                expected: 2
            }),
        );

        let mut short_row = vec![
            vec![Emission::default(); Tixel::NUM_TRANSDUCERS],
            vec![Emission::default(); 3],
        ];
        assert_eq!(
            run(
                &geometry,
                &single_focus(),
                &ascending(&geometry),
                &mut short_row
            ),
            Err(HoloError::DstTransducerCountMismatch {
                device: 1,
                got: 3,
                expected: Tixel::NUM_TRANSDUCERS,
            }),
        );
    }

    #[test]
    fn an_order_index_past_the_last_transducer_is_an_error_not_a_panic() {
        let geometry = geometry(2);
        let num_transducers = geometry.num_transducers();
        let mut order = ascending(&geometry);
        order[1] = num_transducers;
        for intensity in [Intensity::MAX, Intensity::MIN] {
            let mut dst = uniform(&geometry, intensity);
            assert_eq!(
                run(&geometry, &single_focus(), &order, &mut dst),
                Err(HoloError::OrderIndexOutOfRange {
                    index: num_transducers,
                    num_transducers,
                }),
            );
        }
    }

    #[test]
    fn an_order_index_on_a_geometry_without_devices_is_an_error_not_a_panic() {
        let geometry = geometry(0);
        let mut dst = geometry.pattern_buffer();
        assert_eq!(
            run(&geometry, &single_focus(), &[0], &mut dst),
            Err(HoloError::OrderIndexOutOfRange {
                index: 0,
                num_transducers: 0,
            }),
        );
    }

    #[test]
    fn a_focus_on_an_emitting_transducer_is_an_error_and_on_a_silent_one_is_not() {
        let geometry = geometry(2);
        let foci = [
            single_focus()[0],
            AmplitudeTarget {
                point: geometry[1].positions()[5],
                amplitude: 5e3 * Pa,
            },
        ];
        let index = Tixel::NUM_TRANSDUCERS + 5;
        let mut dst = uniform(&geometry, Intensity::MAX);
        assert_eq!(
            run(&geometry, &foci, &ascending(&geometry), &mut dst),
            Err(HoloError::FocusOnTransducer {
                focus: 1,
                device: 1,
                transducer: 5,
            }),
        );

        let mut silent = uniform(&geometry, Intensity::MAX);
        silent[1][5].intensity = Intensity::MIN;
        run(&geometry, &foci, &ascending(&geometry), &mut silent).unwrap();

        let skipped: Vec<usize> = ascending(&geometry)
            .into_iter()
            .filter(|&i| i != index)
            .collect();
        let mut dst = uniform(&geometry, Intensity::MAX);
        run(&geometry, &foci, &skipped, &mut dst).unwrap();
    }

    #[test]
    fn uniform_intensities_focus() {
        let geometry = geometry(1);
        let mut dst = uniform(&geometry, Intensity::MAX);
        run(&geometry, &single_focus(), &ascending(&geometry), &mut dst).unwrap();
        assert!(dst[0].iter().any(|e| e.phase != dst[0][0].phase));
    }

    #[test]
    fn the_given_intensities_scale_the_reached_amplitude() {
        let geometry = geometry(1);
        let focus = [AmplitudeTarget {
            amplitude: 1e3 * Pa,
            ..single_focus()[0]
        }];
        let mut dst = uniform(&geometry, Intensity(64));
        run(&geometry, &focus, &ascending(&geometry), &mut dst).unwrap();

        let reached = field_at(&geometry, focus[0].point, &dst).norm();
        let target = focus[0].amplitude.pascal();
        assert!(
            (reached - target).abs() <= 0.05 * target,
            "reached {reached} Pa for a {target} Pa target"
        );
    }

    #[test]
    fn silent_transducers_are_left_out_of_the_search() {
        let geometry = geometry(1);
        let mut dst = uniform(&geometry, Intensity::MAX);
        for e in &mut dst[0] {
            e.phase = Phase(0x80);
        }
        for e in &mut dst[0][..100] {
            e.intensity = Intensity::MIN;
        }
        let given: Vec<Intensity> = dst[0].iter().map(|e| e.intensity).collect();
        run(&geometry, &single_focus(), &ascending(&geometry), &mut dst).unwrap();
        assert_eq!(
            dst[0].iter().map(|e| e.intensity).collect::<Vec<_>>(),
            given
        );
        assert!(dst[0][..100].iter().all(|e| e.phase == Phase::ZERO));
        assert!(dst[0][100..].iter().any(|e| e.phase != Phase::ZERO));
    }

    #[test]
    fn the_same_order_gives_the_same_phases() {
        let geometry = geometry(2);
        let order: Vec<usize> = (0..geometry.num_transducers())
            .map(|i| (i * 7) % geometry.num_transducers())
            .collect();
        let solve = || {
            let mut dst = uniform(&geometry, Intensity::MAX);
            run(&geometry, &single_focus(), &order, &mut dst).unwrap();
            dst
        };
        assert_eq!(solve(), solve());
    }

    #[test]
    fn indices_past_the_first_device_reach_the_later_device() {
        let geometry = geometry(2);
        let mut dst = uniform(&geometry, Intensity::MAX);
        for e in &mut dst[0] {
            e.intensity = Intensity::MIN;
        }
        let reversed: Vec<usize> = (0..geometry.num_transducers()).rev().collect();
        run(&geometry, &single_focus(), &reversed, &mut dst).unwrap();
        assert!(dst[0].iter().all(|e| e.phase == Phase::ZERO));
        assert!(dst[1].iter().any(|e| e.phase != Phase::ZERO));
    }
}
