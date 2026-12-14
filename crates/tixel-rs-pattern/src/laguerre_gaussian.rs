use tixel_rs_core::common::Length;
use tixel_rs_core::common::units::rad;
use tixel_rs_core::geometry::{Geometry, Point3, UnitVector3};
use tixel_rs_core::value::{Intensity, Phase};

use crate::each::fill_each_transducer;
use crate::gaussian::{
    BeamSample, GaussianBeam, MAX_GAUSSIAN_ORDER, azimuth_basis, write_intensity,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LaguerreGaussianOption {
    pub p: u32,
    pub l: i32,
    pub waist: Length,
}

struct LaguerreGaussianMode {
    beam: GaussianBeam,
    p: u32,
    l: i32,
}

impl LaguerreGaussianMode {
    fn new(
        target: Point3<f32>,
        axis: UnitVector3<f32>,
        option: LaguerreGaussianOption,
        wavelength: Length,
    ) -> Self {
        assert!(
            option.p <= MAX_GAUSSIAN_ORDER,
            "p must be at most {MAX_GAUSSIAN_ORDER}"
        );
        Self {
            beam: GaussianBeam::new(target, axis, azimuth_basis(axis), option.waist, wavelength),
            p: option.p,
            l: option.l,
        }
    }

    fn envelope(&self, s: &BeamSample) -> (f32, f32) {
        let alpha = self.l.unsigned_abs() as f32;
        let arg = 2.0 * s.x.mul_add(s.x, s.y * s.y) / (s.width_mm * s.width_mm);
        (alpha, arg)
    }

    fn phase(&self, position: Point3<f32>) -> Phase {
        let s = self.beam.sample(position);
        let (alpha, arg) = self.envelope(&s);
        let gouy_order = (2 * self.p) as f32 + alpha + 1.0;
        let azimuth = s.y.atan2(s.x);
        let phase = Phase::from(
            self.beam.focus_phase(&s) + (self.l as f32 * azimuth - gouy_order * s.gouy()) * rad,
        );
        let radial = laguerre(self.p, alpha, arg);
        if radial < 0.0 {
            phase + Phase::PI
        } else {
            phase
        }
    }

    fn log_amplitude(&self, position: Point3<f32>) -> f32 {
        let s = self.beam.sample(position);
        let (alpha, arg) = self.envelope(&s);
        let vortex_core = if self.l == 0 {
            0.0
        } else {
            0.5 * alpha * arg.ln()
        };
        s.log_waist_ratio() + vortex_core + laguerre(self.p, alpha, arg).abs().ln() - 0.5 * arg
    }
}

fn laguerre(p: u32, alpha: f32, x: f32) -> f32 {
    if p == 0 {
        return 1.0;
    }
    let mut prev = 1.0;
    let mut cur = 1.0 + alpha - x;
    for k in 1..p {
        let k = k as f32;
        let next = ((2.0 * k + 1.0 + alpha - x) * cur - (k + alpha) * prev) / (k + 1.0);
        prev = cur;
        cur = next;
    }
    cur
}

#[must_use]
#[inline]
pub fn laguerre_gaussian_phase_transducer(
    position: Point3<f32>,
    target: Point3<f32>,
    axis: UnitVector3<f32>,
    option: LaguerreGaussianOption,
    wavelength: Length,
) -> Phase {
    LaguerreGaussianMode::new(target, axis, option, wavelength).phase(position)
}

pub fn laguerre_gaussian_phase(
    geometry: &Geometry,
    target: Point3<f32>,
    axis: UnitVector3<f32>,
    option: LaguerreGaussianOption,
    wavelength: Length,
    dst: &mut [Vec<Phase>],
) {
    let mode = LaguerreGaussianMode::new(target, axis, option, wavelength);
    fill_each_transducer(geometry, dst, |pos| mode.phase(pos));
}

pub fn laguerre_gaussian_intensity(
    geometry: &Geometry,
    target: Point3<f32>,
    axis: UnitVector3<f32>,
    option: LaguerreGaussianOption,
    wavelength: Length,
    dst: &mut [Vec<Intensity>],
) {
    let mode = LaguerreGaussianMode::new(target, axis, option, wavelength);
    write_intensity(geometry, |pos| mode.log_amplitude(pos), dst);
}

#[cfg(test)]
mod tests {
    use tixel_rs_core::geometry::{Device, Tixel, UnitQuaternion, Vector3};
    use tixel_rs_core::units::mm;

    use super::*;
    use crate::focus::focus_phase;
    use crate::focus_transducer;

    const LAMBDA: Length = Length::from_mm(8.5);

    fn option(p: u32, l: i32) -> LaguerreGaussianOption {
        LaguerreGaussianOption {
            p,
            l,
            waist: 10.0 * mm,
        }
    }

    fn single_device_intensity(
        tixel: Tixel,
        target: Point3<f32>,
        axis: UnitVector3<f32>,
        option: LaguerreGaussianOption,
    ) -> Vec<Intensity> {
        let geo = Geometry::new(vec![tixel]);
        let mut dst = geo.intensity_buffer();
        laguerre_gaussian_intensity(&geo, target, axis, option, LAMBDA, &mut dst);
        dst.remove(0)
    }

    fn phase_distance(a: Phase, b: Phase) -> u8 {
        let d = a.0.wrapping_sub(b.0);
        d.min(d.wrapping_neg())
    }

    fn assert_constant_offset(actual: &[Phase], reference: &[Phase]) {
        let offset = Phase(actual[0].0.wrapping_sub(reference[0].0));
        for (&a, &r) in actual.iter().zip(reference) {
            assert!(
                phase_distance(a, r + offset) <= 2,
                "expected {a:?} ≈ {r:?} + {offset:?}"
            );
        }
    }

    #[test]
    fn p0_matches_the_vortex_phase_up_to_a_constant_on_a_perpendicular_plane() {
        let dev: Device = Tixel::default().into();
        let target = dev.center() + Vector3::new(0.0, 0.0, 150.0);
        let axis = Vector3::z_axis();
        for l in [-2_i32, -1, 1, 3] {
            let lg: Vec<_> = dev
                .positions()
                .iter()
                .map(|&pos| {
                    laguerre_gaussian_phase_transducer(pos, target, axis, option(0, l), LAMBDA)
                })
                .collect();
            let vortex: Vec<_> = dev
                .positions()
                .iter()
                .map(|&pos| {
                    let r = pos - target;
                    Phase::from(focus_phase(r, LAMBDA) + l as f32 * r.y.atan2(r.x) * rad)
                })
                .collect();
            assert_constant_offset(&lg, &vortex);
        }
    }

    #[test]
    fn azimuth_advances_by_l_times_the_angle() {
        let target = Point3::new(0.0, 0.0, 150.0);
        let axis = Vector3::z_axis();
        let radius = 40.0_f32;
        for l in [1_i32, 2, -1] {
            let base = laguerre_gaussian_phase_transducer(
                Point3::new(radius, 0.0, 0.0),
                target,
                axis,
                option(0, l),
                LAMBDA,
            );
            let quarter = laguerre_gaussian_phase_transducer(
                Point3::new(0.0, radius, 0.0),
                target,
                axis,
                option(0, l),
                LAMBDA,
            );
            let expected = base + Phase::from(l as f32 * core::f32::consts::FRAC_PI_2 * rad);
            assert!(phase_distance(quarter, expected) <= 1);
        }
    }

    #[test]
    fn fundamental_mode_matches_focus_up_to_a_constant() {
        let dev: Device = Tixel::default().into();
        let target = dev.center() + Vector3::new(0.0, 0.0, 150.0);
        let lg: Vec<_> = dev
            .positions()
            .iter()
            .map(|&pos| {
                laguerre_gaussian_phase_transducer(
                    pos,
                    target,
                    Vector3::z_axis(),
                    option(0, 0),
                    LAMBDA,
                )
            })
            .collect();
        let focus: Vec<_> = dev
            .positions()
            .iter()
            .map(|&pos| focus_transducer(pos, target, LAMBDA))
            .collect();
        assert_constant_offset(&lg, &focus);
    }

    #[test]
    fn radial_node_flips_the_phase_by_pi() {
        let target = Point3::new(0.0, 0.0, 150.0);
        let axis = Vector3::z_axis();
        let opt = option(1, 0);
        let beam = GaussianBeam::new(target, axis, azimuth_basis(axis), opt.waist, LAMBDA);
        let width = beam.sample(Point3::origin()).width_mm;
        let node = width / 2.0_f32.sqrt();

        let inner = Point3::new(node * 0.9, 0.0, 0.0);
        let outer = Point3::new(node * 1.1, 0.0, 0.0);
        let flipped = |pos: Point3<f32>| {
            laguerre_gaussian_phase_transducer(pos, target, axis, opt, LAMBDA)
                - laguerre_gaussian_phase_transducer(pos, target, axis, option(0, 0), LAMBDA)
        };
        let inner_shift = flipped(inner);
        let outer_shift = flipped(outer);
        assert!(phase_distance(outer_shift, inner_shift + Phase::PI) <= 1);
    }

    #[test]
    fn intensity_peaks_at_max_vanishes_on_axis() {
        let dev: Device = Tixel::default().into();
        let target = dev.center() + Vector3::new(0.0, 0.0, 150.0);
        let axis = Vector3::z_axis();
        let pattern = single_device_intensity(Tixel::default(), target, axis, option(0, 1));
        assert_eq!(pattern.iter().max().copied(), Some(Intensity::MAX));

        let on_axis = Point3::new(target.x, target.y, 0.0);
        let mode = LaguerreGaussianMode::new(target, axis, option(0, 1), LAMBDA);
        let log_amplitude = mode.log_amplitude(on_axis);
        assert!(log_amplitude.is_infinite() && log_amplitude.is_sign_negative());
    }

    #[test]
    fn intensity_follows_the_gaussian_envelope() {
        let dev: Device = Tixel::default().into();
        let target = dev.center() + Vector3::new(0.0, 0.0, 150.0);
        let axis = Vector3::z_axis();
        let pattern = single_device_intensity(Tixel::default(), target, axis, option(0, 0));

        let rho = |i: usize| {
            let r = dev.position(i) - target;
            r.x.hypot(r.y)
        };
        let (nearest, _) = (0..Tixel::NUM_TRANSDUCERS)
            .map(|i| (i, rho(i)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap();
        assert_eq!(pattern[nearest], Intensity::MAX);
        for i in 0..Tixel::NUM_TRANSDUCERS {
            for j in 0..Tixel::NUM_TRANSDUCERS {
                if rho(i) + 1.0 < rho(j) {
                    assert!(pattern[i] >= pattern[j]);
                }
            }
        }
    }

    #[test]
    fn underflowing_envelope_still_normalizes() {
        let dev: Device = Tixel::default().into();
        let target = dev.center() + Vector3::new(500.0, 0.0, 1.0);
        let opt = LaguerreGaussianOption {
            p: 2,
            l: 4,
            waist: 0.5 * mm,
        };
        let pattern = single_device_intensity(Tixel::default(), target, Vector3::z_axis(), opt);
        assert_eq!(pattern.iter().max().copied(), Some(Intensity::MAX));
    }

    #[test]
    fn the_highest_order_stays_finite_and_terminates() {
        let target = Point3::new(0.0, 0.0, 150.0);
        let mode = LaguerreGaussianMode::new(
            target,
            Vector3::z_axis(),
            option(MAX_GAUSSIAN_ORDER, 3),
            LAMBDA,
        );
        assert!(mode.log_amplitude(Point3::new(5.0, 0.0, 0.0)).is_finite());
    }

    #[test]
    #[should_panic(expected = "p must be at most 16")]
    fn an_order_above_the_limit_is_rejected() {
        let _ = laguerre_gaussian_phase_transducer(
            Point3::origin(),
            Point3::new(0.0, 0.0, 150.0),
            Vector3::z_axis(),
            option(MAX_GAUSSIAN_ORDER + 1, 0),
            LAMBDA,
        );
    }

    #[test]
    fn geometry_level_matches_transducer_level() {
        let geo = Geometry::new(vec![
            Tixel::default(),
            Tixel::new(Point3::new(200.0, 0.0, 0.0), UnitQuaternion::identity()),
        ]);
        let target = Point3::new(100.0, 66.0, 150.0);
        let axis = UnitVector3::new_normalize(Vector3::new(0.1, -0.2, 1.0));

        let mut dst = geo.phase_buffer();
        laguerre_gaussian_phase(&geo, target, axis, option(1, 2), LAMBDA, &mut dst);
        assert_eq!(dst.len(), geo.num_devices());
        for (slot, dev) in dst.iter().zip(&geo) {
            assert_eq!(slot.len(), dev.num_transducers());
            for (&phase, &pos) in slot.iter().zip(dev.positions()) {
                assert_eq!(
                    phase,
                    laguerre_gaussian_phase_transducer(pos, target, axis, option(1, 2), LAMBDA)
                );
            }
        }
    }

    #[test]
    fn geometry_intensity_is_normalized_across_devices() {
        let geo = Geometry::new(vec![
            Tixel::default(),
            Tixel::new(Point3::new(200.0, 0.0, 0.0), UnitQuaternion::identity()),
        ]);
        let target = geo[0].center() + Vector3::new(0.0, 0.0, 150.0);
        let axis = Vector3::z_axis();

        let mut dst = geo.intensity_buffer();
        laguerre_gaussian_intensity(&geo, target, axis, option(0, 0), LAMBDA, &mut dst);
        let peak = |slot: &Vec<Intensity>| slot.iter().max().copied().unwrap();
        assert_eq!(peak(&dst[0]), Intensity::MAX);
        assert!(peak(&dst[1]) < Intensity::MAX);

        let far = single_device_intensity(
            Tixel::new(Point3::new(200.0, 0.0, 0.0), UnitQuaternion::identity()),
            target,
            axis,
            option(0, 0),
        );
        assert_eq!(peak(&far), Intensity::MAX);
    }

    #[test]
    fn laguerre_matches_closed_forms() {
        for &x in &[0.0_f32, 0.3, 1.0, 2.5, 4.0] {
            for &a in &[0.0_f32, 1.0, 3.0] {
                approx::assert_relative_eq!(laguerre(0, a, x), 1.0);
                approx::assert_relative_eq!(laguerre(1, a, x), 1.0 + a - x, epsilon = 1.0e-5);
                let l2 = f32::midpoint(x * x - 2.0 * (a + 2.0) * x, (a + 1.0) * (a + 2.0));
                approx::assert_relative_eq!(laguerre(2, a, x), l2, epsilon = 1.0e-4);
                let l3 = (-x * x * x + 3.0 * (a + 3.0) * x * x - 3.0 * (a + 2.0) * (a + 3.0) * x
                    + (a + 1.0) * (a + 2.0) * (a + 3.0))
                    / 6.0;
                approx::assert_relative_eq!(laguerre(3, a, x), l3, epsilon = 1.0e-4);
            }
        }
    }
}
