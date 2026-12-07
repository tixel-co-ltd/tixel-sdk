use core::f32::consts::PI;
use core::num::NonZeroU8;

use nalgebra::Complex;

use tixel_rs_core::common::Length;
use tixel_rs_core::geometry::Geometry;
use tixel_rs_core::value::{Intensity, PatternIntensity, Phase};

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

fn intensity_at(intensities: PatternIntensity<'_>, d: usize, t: usize) -> Intensity {
    match intensities {
        PatternIntensity::Uniform(intensity) => intensity,
        PatternIntensity::PerDevice(intensities) => intensities[d][t],
    }
}

#[allow(clippy::many_single_char_names)]
pub fn greedy<'a>(
    geometry: &Geometry,
    foci: &[AmplitudeTarget],
    wavelength: Length,
    intensities: impl Into<PatternIntensity<'a>>,
    order: &[usize],
    option: &GreedyOption,
    dst: &mut [Vec<Phase>],
) -> Result<(), HoloError> {
    let intensities = intensities.into();
    if foci.is_empty() {
        return Err(HoloError::NoFoci);
    }
    validate_dst_len(dst, geometry)?;
    if let PatternIntensity::PerDevice(intensities) = intensities
        && intensities.len() != geometry.num_devices()
    {
        return Err(HoloError::IntensityDeviceCountMismatch {
            got: intensities.len(),
            expected: geometry.num_devices(),
        });
    }

    let k = wavenumber(wavelength);
    let m = foci.len();
    let levels = option.phase_quantization_levels.get();

    let phase_candidates: Vec<Complex<f32>> = (0..levels)
        .map(|i| Complex::new(0.0, 2.0 * PI * f32::from(i) / f32::from(levels)).exp())
        .collect();

    let mut device_offsets = Vec::with_capacity(geometry.num_devices());
    let mut device_directions = Vec::with_capacity(geometry.num_devices());
    let mut offset = 0;
    for (device, (dev, slot)) in geometry.iter().zip(dst.iter_mut()).enumerate() {
        if let PatternIntensity::PerDevice(intensities) = intensities
            && intensities[device].len() != dev.num_transducers()
        {
            return Err(HoloError::IntensityTransducerCountMismatch {
                device,
                got: intensities[device].len(),
                expected: dev.num_transducers(),
            });
        }
        device_offsets.push(offset);
        device_directions.push(dev.axial_direction());
        offset += dev.num_transducers();
        slot.fill(Phase::ZERO);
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
        let intensity = intensity_at(intensities, d, t);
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

        dst[d][t] = phase_of(best_phase);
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

    fn uniform(geometry: &Geometry, intensity: Intensity) -> Vec<Vec<Intensity>> {
        let mut intensities = geometry.intensity_buffer();
        for slot in &mut intensities {
            slot.fill(intensity);
        }
        intensities
    }

    fn field_at(
        geometry: &Geometry,
        target: Point3<f32>,
        intensities: &[Vec<Intensity>],
        phases: &[Vec<Phase>],
    ) -> Complex<f32> {
        let k = wavenumber(wavelength());
        geometry
            .iter()
            .enumerate()
            .flat_map(|(d, dev)| (0..dev.num_transducers()).map(move |t| (d, dev, t)))
            .map(|(d, dev, t)| {
                let amp = f32::from(intensities[d][t].0) / f32::from(Intensity::MAX.0);
                let rad = f32::from(phases[d][t].0) / 256.0 * 2.0 * PI;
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
        intensities: &[Vec<Intensity>],
        order: &[usize],
        dst: &mut [Vec<Phase>],
    ) -> Result<(), HoloError> {
        greedy(
            geometry,
            foci,
            wavelength(),
            intensities,
            order,
            &GreedyOption::default(),
            dst,
        )
    }

    #[test]
    fn empty_foci_is_error() {
        let geometry = geometry(1);
        let intensities = uniform(&geometry, Intensity::MAX);
        let mut dst = geometry.phase_buffer();
        assert_eq!(
            run(
                &geometry,
                &[],
                &intensities,
                &ascending(&geometry),
                &mut dst
            ),
            Err(HoloError::NoFoci)
        );
    }

    #[test]
    fn a_dst_that_does_not_match_the_geometry_is_an_error_not_a_panic() {
        let geometry = geometry(2);
        let intensities = uniform(&geometry, Intensity::MAX);
        let mut dst = vec![vec![Phase::ZERO; Tixel::NUM_TRANSDUCERS]];
        assert_eq!(
            run(
                &geometry,
                &single_focus(),
                &intensities,
                &ascending(&geometry),
                &mut dst
            ),
            Err(HoloError::DstDeviceCountMismatch {
                got: 1,
                expected: 2
            }),
        );

        let mut short_row = vec![
            vec![Phase::ZERO; Tixel::NUM_TRANSDUCERS],
            vec![Phase::ZERO; 3],
        ];
        assert_eq!(
            run(
                &geometry,
                &single_focus(),
                &intensities,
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
    fn intensities_that_do_not_match_the_geometry_are_an_error_not_a_panic() {
        let geometry = geometry(2);
        let mut dst = geometry.phase_buffer();

        let one_device = vec![vec![Intensity::MAX; Tixel::NUM_TRANSDUCERS]];
        assert_eq!(
            run(
                &geometry,
                &single_focus(),
                &one_device,
                &ascending(&geometry),
                &mut dst
            ),
            Err(HoloError::IntensityDeviceCountMismatch {
                got: 1,
                expected: 2
            }),
        );

        let short_row = vec![
            vec![Intensity::MAX; Tixel::NUM_TRANSDUCERS],
            vec![Intensity::MAX; 3],
        ];
        assert_eq!(
            run(
                &geometry,
                &single_focus(),
                &short_row,
                &ascending(&geometry),
                &mut dst
            ),
            Err(HoloError::IntensityTransducerCountMismatch {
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
            let mut dst = geometry.phase_buffer();
            assert_eq!(
                run(
                    &geometry,
                    &single_focus(),
                    &uniform(&geometry, intensity),
                    &order,
                    &mut dst
                ),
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
        let mut dst = geometry.phase_buffer();
        assert_eq!(
            run(&geometry, &single_focus(), &[], &[0], &mut dst),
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
        let full = uniform(&geometry, Intensity::MAX);
        let mut dst = geometry.phase_buffer();
        assert_eq!(
            run(&geometry, &foci, &full, &ascending(&geometry), &mut dst),
            Err(HoloError::FocusOnTransducer {
                focus: 1,
                device: 1,
                transducer: 5,
            }),
        );

        let mut silent = uniform(&geometry, Intensity::MAX);
        silent[1][5] = Intensity::MIN;
        run(&geometry, &foci, &silent, &ascending(&geometry), &mut dst).unwrap();

        let skipped: Vec<usize> = ascending(&geometry)
            .into_iter()
            .filter(|&i| i != index)
            .collect();
        run(&geometry, &foci, &full, &skipped, &mut dst).unwrap();
    }

    #[test]
    fn uniform_intensities_focus() {
        let geometry = geometry(1);
        let intensities = uniform(&geometry, Intensity::MAX);
        let mut dst = geometry.phase_buffer();
        run(
            &geometry,
            &single_focus(),
            &intensities,
            &ascending(&geometry),
            &mut dst,
        )
        .unwrap();
        assert!(dst[0].iter().any(|&p| p != dst[0][0]));

        let mut direct = geometry.phase_buffer();
        greedy(
            &geometry,
            &single_focus(),
            wavelength(),
            Intensity::MAX,
            &ascending(&geometry),
            &GreedyOption::default(),
            &mut direct,
        )
        .unwrap();
        assert_eq!(direct, dst);
    }

    #[test]
    fn the_given_intensities_scale_the_reached_amplitude() {
        let geometry = geometry(1);
        let focus = [AmplitudeTarget {
            amplitude: 1e3 * Pa,
            ..single_focus()[0]
        }];
        let weak = uniform(&geometry, Intensity(64));
        let mut dst = geometry.phase_buffer();
        run(&geometry, &focus, &weak, &ascending(&geometry), &mut dst).unwrap();

        let reached = field_at(&geometry, focus[0].point, &weak, &dst).norm();
        let target = focus[0].amplitude.pascal();
        assert!(
            (reached - target).abs() <= 0.05 * target,
            "reached {reached} Pa for a {target} Pa target"
        );
    }

    #[test]
    fn silent_transducers_are_left_out_of_the_search() {
        let geometry = geometry(1);
        let mut intensities = uniform(&geometry, Intensity::MAX);
        for i in &mut intensities[0][..100] {
            *i = Intensity::MIN;
        }
        let mut dst = geometry.phase_buffer();
        for slot in &mut dst {
            slot.fill(Phase(0x80));
        }
        run(
            &geometry,
            &single_focus(),
            &intensities,
            &ascending(&geometry),
            &mut dst,
        )
        .unwrap();
        assert!(dst[0][..100].iter().all(|&p| p == Phase::ZERO));
        assert!(dst[0][100..].iter().any(|&p| p != Phase::ZERO));
    }

    #[test]
    fn the_same_order_gives_the_same_phases() {
        let geometry = geometry(2);
        let intensities = uniform(&geometry, Intensity::MAX);
        let order: Vec<usize> = (0..geometry.num_transducers())
            .map(|i| (i * 7) % geometry.num_transducers())
            .collect();
        let solve = || {
            let mut dst = geometry.phase_buffer();
            run(&geometry, &single_focus(), &intensities, &order, &mut dst).unwrap();
            dst
        };
        assert_eq!(solve(), solve());
    }

    #[test]
    fn indices_past_the_first_device_reach_the_later_device() {
        let geometry = geometry(2);
        let mut intensities = uniform(&geometry, Intensity::MAX);
        intensities[0].fill(Intensity::MIN);
        let reversed: Vec<usize> = (0..geometry.num_transducers()).rev().collect();
        let mut dst = geometry.phase_buffer();
        run(
            &geometry,
            &single_focus(),
            &intensities,
            &reversed,
            &mut dst,
        )
        .unwrap();
        assert!(dst[0].iter().all(|&p| p == Phase::ZERO));
        assert!(dst[1].iter().any(|&p| p != Phase::ZERO));
    }
}
