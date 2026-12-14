use nalgebra::Complex;

use tixel_rs_core::common::Length;
use tixel_rs_core::geometry::{Geometry, Point3, TransducerMask, UnitVector3};
use tixel_rs_core::value::{Intensity, Phase};

use crate::amplitude_target::AmplitudeTarget;
use crate::backend::LinAlgBackend;
use crate::constraint::IntensityConstraint;
use crate::directivity::Directivity;
use crate::error::HoloError;
use crate::propagation::{reject_focus_on_transducer, validate_dst_len, wavenumber};

#[allow(clippy::too_many_arguments)]
pub(crate) fn synthesize<B, F>(
    backend: &B,
    geometry: &Geometry,
    foci: &[AmplitudeTarget],
    wavelength: Length,
    constraint: IntensityConstraint,
    directivity: Directivity,
    mask: TransducerMask<'_>,
    phases: &mut [Vec<Phase>],
    intensities: &mut [Vec<Intensity>],
    solve: F,
) -> Result<(), HoloError>
where
    B: LinAlgBackend,
    F: FnOnce(&B, &B::Matrix, &B::Vector, usize) -> B::Vector,
{
    if foci.is_empty() {
        return Err(HoloError::NoFoci);
    }
    mask.validate(geometry)?;
    validate_dst_len(phases, geometry)?;
    validate_dst_len(intensities, geometry)?;
    reject_focus_on_enabled_transducer(geometry, mask, foci)?;

    let k = wavenumber(wavelength);
    let (tr_pos, tr_dir) = enabled_transducers(geometry, mask);
    let enabled = tr_pos.len();
    let g = backend.propagation_matrix(&tr_pos, &tr_dir, foci, k, directivity);
    let amps = target_amplitudes(backend, foci);
    let q = solve(backend, &g, &amps, enabled);
    quantize(backend, &q, constraint, mask, enabled, phases, intensities);
    Ok(())
}

fn reject_focus_on_enabled_transducer(
    geometry: &Geometry,
    mask: TransducerMask<'_>,
    foci: &[AmplitudeTarget],
) -> Result<(), HoloError> {
    for (d, dev) in geometry.iter().enumerate() {
        for (t, &pos) in dev.positions().iter().enumerate() {
            if mask.is_enabled(d, t) {
                reject_focus_on_transducer(foci, d, t, pos)?;
            }
        }
    }
    Ok(())
}

pub(crate) fn enabled_transducers(
    geometry: &Geometry,
    mask: TransducerMask<'_>,
) -> (Vec<Point3<f32>>, Vec<UnitVector3<f32>>) {
    let n = mask.num_enabled(geometry);
    let mut tr_pos = Vec::with_capacity(n);
    let mut tr_dir = Vec::with_capacity(n);
    for (d, dev) in geometry.iter().enumerate() {
        let dir = dev.axial_direction();
        for (t, &pos) in dev.positions().iter().enumerate() {
            if mask.is_enabled(d, t) {
                tr_pos.push(pos);
                tr_dir.push(dir);
            }
        }
    }
    (tr_pos, tr_dir)
}

#[must_use]
pub(crate) fn target_amplitudes<B: LinAlgBackend>(
    backend: &B,
    foci: &[AmplitudeTarget],
) -> B::Vector {
    backend.make_vector(
        foci.iter()
            .map(|f| Complex::new(f.amplitude.pascal(), 0.0))
            .collect(),
    )
}

fn quantize<B: LinAlgBackend>(
    backend: &B,
    q: &B::Vector,
    constraint: IntensityConstraint,
    mask: TransducerMask<'_>,
    enabled: usize,
    phases: &mut [Vec<Phase>],
    intensities: &mut [Vec<Intensity>],
) {
    let (p, i) = backend.quantize(q, constraint);
    debug_assert_eq!(
        p.len(),
        enabled,
        "backend must return one phase per enabled transducer"
    );
    debug_assert_eq!(p.len(), i.len());
    scatter(&p, mask, Phase::ZERO, phases);
    scatter(&i, mask, Intensity::MIN, intensities);
}

fn scatter<T: Copy>(e: &[T], mask: TransducerMask<'_>, null: T, dst: &mut [Vec<T>]) {
    match mask {
        TransducerMask::AllEnabled => {
            let mut at = 0;
            for slot in dst {
                let n = slot.len().min(e.len() - at);
                slot[..n].copy_from_slice(&e[at..][..n]);
                at += n;
            }
        }
        TransducerMask::Masked(_) => {
            let mut idx = 0;
            for (d, slot) in dst.iter_mut().enumerate() {
                for (t, out) in slot.iter_mut().enumerate() {
                    *out = if mask.is_enabled(d, t) {
                        idx += 1;
                        e[idx - 1]
                    } else {
                        null
                    };
                }
            }
        }
        _ => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use tixel_rs_core::geometry::{Geometry, Tixel, TransducerMask, Vector3};
    use tixel_rs_core::value::{Intensity, Phase};

    use crate::amp::Pa;
    use crate::amplitude_target::AmplitudeTarget;
    use crate::error::HoloError;
    use crate::test_utils::{ALGORITHMS, Slot, geometry, slot};

    fn problem(g: &Geometry, nf: usize) -> Vec<AmplitudeTarget> {
        (0..nf)
            .map(|i| AmplitudeTarget {
                point: g.center() + Vector3::new(i as f32 * 7.0, 0.0, 120.0 + i as f32 * 5.0),
                amplitude: (3e3 + i as f32 * 100.0) * Pa,
            })
            .collect()
    }

    fn filled(g: &Geometry, phase: Phase, intensity: Intensity) -> Slot {
        (
            vec![vec![phase; Tixel::NUM_TRANSDUCERS]; g.num_devices()],
            vec![vec![intensity; Tixel::NUM_TRANSDUCERS]; g.num_devices()],
        )
    }

    #[test]
    fn all_masked_writes_the_inactive_value_everywhere() {
        let g = geometry(2);
        let masked: Vec<Vec<bool>> = vec![vec![false; Tixel::NUM_TRANSDUCERS]; g.num_devices()];
        let mask = TransducerMask::Masked(&masked);
        let foci = problem(&g, 2);

        let inactive = filled(&g, Phase::ZERO, Intensity::MIN);

        for (name, single) in ALGORITHMS {
            let mut dst = filled(&g, Phase(0x7F), Intensity(0xFF));
            single(&g, &foci, mask, &mut dst).unwrap();
            assert_eq!(dst, inactive, "{name}");
        }
    }

    #[test]
    fn a_focus_on_an_enabled_transducer_is_an_error_and_on_a_masked_one_is_not() {
        let g = geometry(2);
        let mut foci = problem(&g, 3);
        foci[2].point = g[1].positions()[5];

        let mut enabled = vec![vec![true; Tixel::NUM_TRANSDUCERS]; g.num_devices()];
        enabled[1][5] = false;

        for (name, single) in ALGORITHMS {
            let mut dst = slot(&g);
            assert_eq!(
                single(&g, &foci, TransducerMask::AllEnabled, &mut dst),
                Err(HoloError::FocusOnTransducer {
                    focus: 2,
                    device: 1,
                    transducer: 5,
                }),
                "{name}"
            );

            single(&g, &foci, TransducerMask::Masked(&enabled), &mut dst).unwrap();
            assert!(
                dst.1.iter().flatten().any(|&i| i != Intensity::MIN),
                "{name}"
            );
        }
    }

    #[test]
    fn a_dst_that_does_not_match_the_geometry_is_an_error_not_a_panic() {
        let g = geometry(2);
        let foci = problem(&g, 2);

        let want = Err(HoloError::DstDeviceCountMismatch {
            got: 1,
            expected: 2,
        });

        for (name, single) in ALGORITHMS {
            let mut short = slot(&geometry(1));
            assert_eq!(
                single(&g, &foci, TransducerMask::AllEnabled, &mut short),
                want,
                "{name} phases"
            );
            let mut short_intensities = (slot(&g).0, slot(&geometry(1)).1);
            assert_eq!(
                single(
                    &g,
                    &foci,
                    TransducerMask::AllEnabled,
                    &mut short_intensities
                ),
                want,
                "{name} intensities"
            );

            let mut long_row = slot(&g);
            long_row.1[1].push(Intensity::MIN);
            assert_eq!(
                single(&g, &foci, TransducerMask::AllEnabled, &mut long_row),
                Err(HoloError::DstTransducerCountMismatch {
                    device: 1,
                    got: Tixel::NUM_TRANSDUCERS + 1,
                    expected: Tixel::NUM_TRANSDUCERS,
                }),
                "{name} intensity row"
            );
        }
    }
}
