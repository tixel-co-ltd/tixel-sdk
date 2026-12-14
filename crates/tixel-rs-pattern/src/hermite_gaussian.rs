use core::f32::consts::SQRT_2;

use tixel_rs_core::common::Length;
use tixel_rs_core::common::units::rad;
use tixel_rs_core::geometry::{Geometry, Point3, UnitVector3};
use tixel_rs_core::value::{Intensity, Phase};

use crate::each::fill_each_transducer;
use crate::gaussian::{
    AzimuthBasis, BeamSample, GaussianBeam, MAX_GAUSSIAN_ORDER, azimuth_basis, write_intensity,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HermiteGaussianOption {
    pub m: u32,
    pub n: u32,
    pub waist: Length,
}

fn hermite_basis(axis: UnitVector3<f32>, x_dir: UnitVector3<f32>) -> AzimuthBasis {
    let a = axis.into_inner();
    (x_dir.into_inner() - a * a.dot(&x_dir))
        .try_normalize(1.0e-6)
        .map_or_else(
            || azimuth_basis(axis),
            |u| AzimuthBasis { u, v: a.cross(&u) },
        )
}

struct HermiteGaussianMode {
    beam: GaussianBeam,
    m: u32,
    n: u32,
}

impl HermiteGaussianMode {
    fn new(
        target: Point3<f32>,
        axis: UnitVector3<f32>,
        x_dir: UnitVector3<f32>,
        option: HermiteGaussianOption,
        wavelength: Length,
    ) -> Self {
        assert!(
            option.m <= MAX_GAUSSIAN_ORDER && option.n <= MAX_GAUSSIAN_ORDER,
            "m and n must be at most {MAX_GAUSSIAN_ORDER}"
        );
        Self {
            beam: GaussianBeam::new(
                target,
                axis,
                hermite_basis(axis, x_dir),
                option.waist,
                wavelength,
            ),
            m: option.m,
            n: option.n,
        }
    }

    fn envelope(&self, s: &BeamSample) -> (f32, f32) {
        let xi = SQRT_2 * s.x / s.width_mm;
        let eta = SQRT_2 * s.y / s.width_mm;
        (
            hermite(self.m, xi) * hermite(self.n, eta),
            0.5 * xi.mul_add(xi, eta * eta),
        )
    }

    fn phase(&self, position: Point3<f32>) -> Phase {
        let s = self.beam.sample(position);
        let gouy_order = (self.m + self.n) as f32 + 1.0;
        let phase = Phase::from(self.beam.focus_phase(&s) - gouy_order * s.gouy() * rad);
        let (polynomial, _) = self.envelope(&s);
        if polynomial < 0.0 {
            phase + Phase::PI
        } else {
            phase
        }
    }

    fn log_amplitude(&self, position: Point3<f32>) -> f32 {
        let s = self.beam.sample(position);
        let (polynomial, decay) = self.envelope(&s);
        s.log_waist_ratio() + polynomial.abs().ln() - decay
    }
}

fn hermite(n: u32, x: f32) -> f32 {
    if n == 0 {
        return 1.0;
    }
    let mut prev = 1.0;
    let mut cur = 2.0 * x;
    for k in 1..n {
        let next = 2.0 * x * cur - 2.0 * k as f32 * prev;
        prev = cur;
        cur = next;
    }
    cur
}

#[must_use]
#[inline]
pub fn hermite_gaussian_phase_transducer(
    position: Point3<f32>,
    target: Point3<f32>,
    axis: UnitVector3<f32>,
    x_dir: UnitVector3<f32>,
    option: HermiteGaussianOption,
    wavelength: Length,
) -> Phase {
    HermiteGaussianMode::new(target, axis, x_dir, option, wavelength).phase(position)
}

pub fn hermite_gaussian_phase(
    geometry: &Geometry,
    target: Point3<f32>,
    axis: UnitVector3<f32>,
    x_dir: UnitVector3<f32>,
    option: HermiteGaussianOption,
    wavelength: Length,
    dst: &mut [Vec<Phase>],
) {
    let mode = HermiteGaussianMode::new(target, axis, x_dir, option, wavelength);
    fill_each_transducer(geometry, dst, |pos| mode.phase(pos));
}

pub fn hermite_gaussian_intensity(
    geometry: &Geometry,
    target: Point3<f32>,
    axis: UnitVector3<f32>,
    x_dir: UnitVector3<f32>,
    option: HermiteGaussianOption,
    wavelength: Length,
    dst: &mut [Vec<Intensity>],
) {
    let mode = HermiteGaussianMode::new(target, axis, x_dir, option, wavelength);
    write_intensity(geometry, |pos| mode.log_amplitude(pos), dst);
}

#[cfg(test)]
mod tests {
    use tixel_rs_core::geometry::{Device, Tixel, UnitQuaternion, Vector3};
    use tixel_rs_core::units::mm;

    use super::*;
    use crate::focus_transducer;

    const LAMBDA: Length = Length::from_mm(8.5);

    fn option(m: u32, n: u32) -> HermiteGaussianOption {
        HermiteGaussianOption {
            m,
            n,
            waist: 10.0 * mm,
        }
    }

    fn phase_distance(a: Phase, b: Phase) -> u8 {
        let d = a.0.wrapping_sub(b.0);
        d.min(d.wrapping_neg())
    }

    #[test]
    fn fundamental_mode_matches_focus_up_to_a_constant() {
        let dev: Device = Tixel::default().into();
        let target = dev.center() + Vector3::new(0.0, 0.0, 150.0);
        let axis = Vector3::z_axis();
        let first = dev.position(0);
        let offset = hermite_gaussian_phase_transducer(
            first,
            target,
            axis,
            Vector3::x_axis(),
            option(0, 0),
            LAMBDA,
        ) - focus_transducer(first, target, LAMBDA);
        for &pos in dev.positions() {
            let hg = hermite_gaussian_phase_transducer(
                pos,
                target,
                axis,
                Vector3::x_axis(),
                option(0, 0),
                LAMBDA,
            );
            assert!(phase_distance(hg, focus_transducer(pos, target, LAMBDA) + offset) <= 2);
        }
    }

    #[test]
    fn first_order_mode_is_a_twin_trap_across_the_node_plane() {
        let dev: Device = Tixel::default().into();
        let target = dev.center() + Vector3::new(0.0, 0.0, 150.0);
        let axis = Vector3::z_axis();
        let x_dir = Vector3::x_axis();
        let twin = |pos: Point3<f32>| {
            let base = focus_transducer(pos, target, LAMBDA);
            if pos.x < target.x {
                base + Phase::PI
            } else {
                base
            }
        };
        let first = dev.position(0);
        let offset =
            hermite_gaussian_phase_transducer(first, target, axis, x_dir, option(1, 0), LAMBDA)
                - twin(first);
        for &pos in dev.positions() {
            if approx::abs_diff_eq!(pos.x, target.x, epsilon = 1.0e-3) {
                continue;
            }
            let hg =
                hermite_gaussian_phase_transducer(pos, target, axis, x_dir, option(1, 0), LAMBDA);
            assert!(phase_distance(hg, twin(pos) + offset) <= 2);
        }
    }

    #[test]
    fn x_dir_rotates_the_node_line() {
        let target = Point3::new(0.0, 0.0, 150.0);
        let axis = Vector3::z_axis();
        let x = Vector3::x_axis();
        let y = Vector3::y_axis();
        let d = 30.0_f32;
        let along_x = |x_dir| {
            hermite_gaussian_phase_transducer(
                Point3::new(d, 0.0, 0.0),
                target,
                axis,
                x_dir,
                option(1, 0),
                LAMBDA,
            ) - hermite_gaussian_phase_transducer(
                Point3::new(-d, 0.0, 0.0),
                target,
                axis,
                x_dir,
                option(1, 0),
                LAMBDA,
            )
        };
        assert_eq!(along_x(x), Phase::PI);
        assert_eq!(along_x(y), Phase::ZERO);
    }

    #[test]
    fn x_dir_is_projected_and_falls_back_when_parallel() {
        let axis = Vector3::z_axis();
        let tilted = UnitVector3::new_normalize(Vector3::new(1.0, 0.0, 5.0));
        let basis = hermite_basis(axis, tilted);
        approx::assert_abs_diff_eq!(basis.u, Vector3::x(), epsilon = 1.0e-6);
        approx::assert_abs_diff_eq!(basis.v, Vector3::y(), epsilon = 1.0e-6);

        let parallel = hermite_basis(axis, axis);
        let fallback = azimuth_basis(axis);
        assert_eq!(parallel.u, fallback.u);
        assert_eq!(parallel.v, fallback.v);
    }

    #[test]
    fn intensity_vanishes_on_the_node_plane() {
        let geo = Geometry::new(vec![Tixel::default()]);
        let target = geo[0].center() + Vector3::new(0.0, 0.0, 150.0);
        let axis = Vector3::z_axis();
        let mut dst = geo.intensity_buffer();
        hermite_gaussian_intensity(
            &geo,
            target,
            axis,
            Vector3::x_axis(),
            option(1, 0),
            LAMBDA,
            &mut dst,
        );
        assert_eq!(dst[0].iter().max().copied(), Some(Intensity::MAX));

        let mode = HermiteGaussianMode::new(target, axis, Vector3::x_axis(), option(1, 0), LAMBDA);
        let on_node = Point3::new(target.x, target.y + 20.0, 0.0);
        let log_amplitude = mode.log_amplitude(on_node);
        assert!(log_amplitude.is_infinite() && log_amplitude.is_sign_negative());
    }

    #[test]
    fn the_highest_order_stays_finite_within_the_envelope() {
        let target = Point3::new(0.0, 0.0, 150.0);
        let mode = HermiteGaussianMode::new(
            target,
            Vector3::z_axis(),
            Vector3::x_axis(),
            option(MAX_GAUSSIAN_ORDER, MAX_GAUSSIAN_ORDER),
            LAMBDA,
        );
        for (x, y) in [(0.0, 0.0), (3.0, 4.0), (160.0, 0.0), (115.0, 115.0)] {
            let s = mode.beam.sample(Point3::new(x, y, 0.0));
            let (polynomial, _) = mode.envelope(&s);
            assert!(polynomial.is_finite());
        }
    }

    #[test]
    #[should_panic(expected = "m and n must be at most 16")]
    fn an_order_above_the_limit_is_rejected() {
        let _ = hermite_gaussian_phase_transducer(
            Point3::origin(),
            Point3::new(0.0, 0.0, 150.0),
            Vector3::z_axis(),
            Vector3::x_axis(),
            option(0, MAX_GAUSSIAN_ORDER + 1),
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
        let x_dir = UnitVector3::new_normalize(Vector3::new(1.0, 1.0, 0.0));

        let mut dst = geo.phase_buffer();
        hermite_gaussian_phase(&geo, target, axis, x_dir, option(2, 1), LAMBDA, &mut dst);
        assert_eq!(dst.len(), geo.num_devices());
        for (slot, dev) in dst.iter().zip(&geo) {
            assert_eq!(slot.len(), dev.num_transducers());
            for (&phase, &pos) in slot.iter().zip(dev.positions()) {
                assert_eq!(
                    phase,
                    hermite_gaussian_phase_transducer(
                        pos,
                        target,
                        axis,
                        x_dir,
                        option(2, 1),
                        LAMBDA
                    )
                );
            }
        }
    }

    #[test]
    fn hermite_matches_closed_forms() {
        for &x in &[-2.0_f32, -0.5, 0.0, 0.7, 1.5] {
            approx::assert_relative_eq!(hermite(0, x), 1.0);
            approx::assert_relative_eq!(hermite(1, x), 2.0 * x);
            approx::assert_relative_eq!(hermite(2, x), 4.0 * x * x - 2.0, epsilon = 1.0e-5);
            approx::assert_relative_eq!(
                hermite(3, x),
                8.0 * x * x * x - 12.0 * x,
                epsilon = 1.0e-4
            );
        }
    }
}
