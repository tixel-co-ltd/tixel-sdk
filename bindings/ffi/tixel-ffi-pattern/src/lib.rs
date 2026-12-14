mod buffer;

use tixel_ffi_abi::{
    Buffer, IntensityBuffer, PhaseBuffer, TIXEL_ERR, TIXEL_OK, handle_mut, handle_ref, slice_ref,
};
use tixel_rs_core::{Angle, Geometry, Length, Point3, UnitVector3, Vector3, Velocity};

unsafe fn point(p: *const f32) -> Option<Point3<f32>> {
    let p = unsafe { slice_ref(p, 3) }?;
    Some(Point3::new(p[0], p[1], p[2]))
}

unsafe fn unit_vector(p: *const f32) -> Option<UnitVector3<f32>> {
    let p = unsafe { slice_ref(p, 3) }?;
    UnitVector3::try_new(Vector3::new(p[0], p[1], p[2]), 1.0e-6)
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_pattern_wavelength(sound_speed_mm_per_s: f32) -> f32 {
    tixel_rs_pattern::wavelength(Velocity::from_mm_s(sound_speed_mm_per_s)).mm()
}

unsafe fn with_geometry_buffer<T>(
    geometry: *const Geometry,
    buffer: *mut Buffer<T>,
    f: impl FnOnce(&Geometry, &mut [Vec<T>]),
) -> i32 {
    let (Some(geometry), Some(buffer)) = (unsafe { handle_ref(geometry) }, unsafe {
        handle_mut(buffer)
    }) else {
        return TIXEL_ERR;
    };
    if buffer.0.len() != geometry.num_devices() {
        return TIXEL_ERR;
    }
    f(geometry, &mut buffer.0);
    TIXEL_OK
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_pattern_focus(
    geometry: *const Geometry,
    target: *const f32,
    wavelength_mm: f32,
    buffer: *mut PhaseBuffer,
) -> i32 {
    let Some(target) = (unsafe { point(target) }) else {
        return TIXEL_ERR;
    };
    unsafe {
        with_geometry_buffer(geometry, buffer, |geometry, buf| {
            tixel_rs_pattern::focus(geometry, target, Length::from_mm(wavelength_mm), buf);
        })
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_pattern_focus_transducer(
    position: *const f32,
    target: *const f32,
    wavelength_mm: f32,
    out: *mut u8,
) -> i32 {
    let (Some(position), Some(target)) = (unsafe { point(position) }, unsafe { point(target) })
    else {
        return TIXEL_ERR;
    };
    let Some(out) = (unsafe { out.as_mut() }) else {
        return TIXEL_ERR;
    };
    *out = tixel_rs_pattern::focus_transducer(position, target, Length::from_mm(wavelength_mm)).0;
    TIXEL_OK
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_pattern_plane(
    geometry: *const Geometry,
    dir: *const f32,
    wavelength_mm: f32,
    buffer: *mut PhaseBuffer,
) -> i32 {
    let Some(dir) = (unsafe { unit_vector(dir) }) else {
        return TIXEL_ERR;
    };
    unsafe {
        with_geometry_buffer(geometry, buffer, |geometry, buf| {
            tixel_rs_pattern::plane(geometry, dir, Length::from_mm(wavelength_mm), buf);
        })
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_pattern_plane_transducer(
    position: *const f32,
    dir: *const f32,
    wavelength_mm: f32,
    out: *mut u8,
) -> i32 {
    let (Some(position), Some(dir)) = (unsafe { point(position) }, unsafe { unit_vector(dir) })
    else {
        return TIXEL_ERR;
    };
    let Some(out) = (unsafe { out.as_mut() }) else {
        return TIXEL_ERR;
    };
    *out = tixel_rs_pattern::plane_transducer(position, dir, Length::from_mm(wavelength_mm)).0;
    TIXEL_OK
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_pattern_bessel(
    geometry: *const Geometry,
    apex: *const f32,
    dir: *const f32,
    theta_rad: f32,
    wavelength_mm: f32,
    buffer: *mut PhaseBuffer,
) -> i32 {
    let (Some(apex), Some(dir)) = (unsafe { point(apex) }, unsafe { unit_vector(dir) }) else {
        return TIXEL_ERR;
    };
    unsafe {
        with_geometry_buffer(geometry, buffer, |geometry, buf| {
            tixel_rs_pattern::bessel(
                geometry,
                apex,
                dir,
                Angle::from_rad(theta_rad),
                Length::from_mm(wavelength_mm),
                buf,
            );
        })
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_pattern_bessel_transducer(
    position: *const f32,
    apex: *const f32,
    dir: *const f32,
    theta_rad: f32,
    wavelength_mm: f32,
    out: *mut u8,
) -> i32 {
    let (Some(position), Some(apex), Some(dir)) =
        (unsafe { point(position) }, unsafe { point(apex) }, unsafe {
            unit_vector(dir)
        })
    else {
        return TIXEL_ERR;
    };
    let Some(out) = (unsafe { out.as_mut() }) else {
        return TIXEL_ERR;
    };
    *out = tixel_rs_pattern::bessel_transducer(
        position,
        apex,
        dir,
        Angle::from_rad(theta_rad),
        Length::from_mm(wavelength_mm),
    )
    .0;
    TIXEL_OK
}

fn waist(waist_mm: f32) -> Option<Length> {
    (waist_mm.is_finite() && waist_mm > 0.0).then(|| Length::from_mm(waist_mm))
}

fn laguerre_gaussian_option(
    p: u32,
    l: i32,
    waist_mm: f32,
) -> Option<tixel_rs_pattern::LaguerreGaussianOption> {
    (p <= tixel_rs_pattern::MAX_GAUSSIAN_ORDER).then_some(())?;
    Some(tixel_rs_pattern::LaguerreGaussianOption {
        p,
        l,
        waist: waist(waist_mm)?,
    })
}

fn hermite_gaussian_option(
    m: u32,
    n: u32,
    waist_mm: f32,
) -> Option<tixel_rs_pattern::HermiteGaussianOption> {
    (m.max(n) <= tixel_rs_pattern::MAX_GAUSSIAN_ORDER).then_some(())?;
    Some(tixel_rs_pattern::HermiteGaussianOption {
        m,
        n,
        waist: waist(waist_mm)?,
    })
}

#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn tixel_pattern_laguerre_gaussian_phase(
    geometry: *const Geometry,
    target: *const f32,
    axis: *const f32,
    p: u32,
    l: i32,
    waist_mm: f32,
    wavelength_mm: f32,
    buffer: *mut PhaseBuffer,
) -> i32 {
    let (Some(target), Some(axis), Some(option)) = (
        unsafe { point(target) },
        unsafe { unit_vector(axis) },
        laguerre_gaussian_option(p, l, waist_mm),
    ) else {
        return TIXEL_ERR;
    };
    unsafe {
        with_geometry_buffer(geometry, buffer, |geometry, buf| {
            tixel_rs_pattern::laguerre_gaussian_phase(
                geometry,
                target,
                axis,
                option,
                Length::from_mm(wavelength_mm),
                buf,
            );
        })
    }
}

#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn tixel_pattern_laguerre_gaussian_phase_transducer(
    position: *const f32,
    target: *const f32,
    axis: *const f32,
    p: u32,
    l: i32,
    waist_mm: f32,
    wavelength_mm: f32,
    out: *mut u8,
) -> i32 {
    let (Some(position), Some(target), Some(axis), Some(option)) = (
        unsafe { point(position) },
        unsafe { point(target) },
        unsafe { unit_vector(axis) },
        laguerre_gaussian_option(p, l, waist_mm),
    ) else {
        return TIXEL_ERR;
    };
    let Some(out) = (unsafe { out.as_mut() }) else {
        return TIXEL_ERR;
    };
    *out = tixel_rs_pattern::laguerre_gaussian_phase_transducer(
        position,
        target,
        axis,
        option,
        Length::from_mm(wavelength_mm),
    )
    .0;
    TIXEL_OK
}

#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn tixel_pattern_laguerre_gaussian_intensity(
    geometry: *const Geometry,
    target: *const f32,
    axis: *const f32,
    p: u32,
    l: i32,
    waist_mm: f32,
    wavelength_mm: f32,
    buffer: *mut IntensityBuffer,
) -> i32 {
    let (Some(target), Some(axis), Some(option)) = (
        unsafe { point(target) },
        unsafe { unit_vector(axis) },
        laguerre_gaussian_option(p, l, waist_mm),
    ) else {
        return TIXEL_ERR;
    };
    unsafe {
        with_geometry_buffer(geometry, buffer, |geometry, buf| {
            tixel_rs_pattern::laguerre_gaussian_intensity(
                geometry,
                target,
                axis,
                option,
                Length::from_mm(wavelength_mm),
                buf,
            );
        })
    }
}

#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn tixel_pattern_hermite_gaussian_phase(
    geometry: *const Geometry,
    target: *const f32,
    axis: *const f32,
    x_dir: *const f32,
    m: u32,
    n: u32,
    waist_mm: f32,
    wavelength_mm: f32,
    buffer: *mut PhaseBuffer,
) -> i32 {
    let (Some(target), Some(axis), Some(x_dir), Some(option)) = (
        unsafe { point(target) },
        unsafe { unit_vector(axis) },
        unsafe { unit_vector(x_dir) },
        hermite_gaussian_option(m, n, waist_mm),
    ) else {
        return TIXEL_ERR;
    };
    unsafe {
        with_geometry_buffer(geometry, buffer, |geometry, buf| {
            tixel_rs_pattern::hermite_gaussian_phase(
                geometry,
                target,
                axis,
                x_dir,
                option,
                Length::from_mm(wavelength_mm),
                buf,
            );
        })
    }
}

#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn tixel_pattern_hermite_gaussian_phase_transducer(
    position: *const f32,
    target: *const f32,
    axis: *const f32,
    x_dir: *const f32,
    m: u32,
    n: u32,
    waist_mm: f32,
    wavelength_mm: f32,
    out: *mut u8,
) -> i32 {
    let (Some(position), Some(target), Some(axis), Some(x_dir), Some(option)) = (
        unsafe { point(position) },
        unsafe { point(target) },
        unsafe { unit_vector(axis) },
        unsafe { unit_vector(x_dir) },
        hermite_gaussian_option(m, n, waist_mm),
    ) else {
        return TIXEL_ERR;
    };
    let Some(out) = (unsafe { out.as_mut() }) else {
        return TIXEL_ERR;
    };
    *out = tixel_rs_pattern::hermite_gaussian_phase_transducer(
        position,
        target,
        axis,
        x_dir,
        option,
        Length::from_mm(wavelength_mm),
    )
    .0;
    TIXEL_OK
}

#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn tixel_pattern_hermite_gaussian_intensity(
    geometry: *const Geometry,
    target: *const f32,
    axis: *const f32,
    x_dir: *const f32,
    m: u32,
    n: u32,
    waist_mm: f32,
    wavelength_mm: f32,
    buffer: *mut IntensityBuffer,
) -> i32 {
    let (Some(target), Some(axis), Some(x_dir), Some(option)) = (
        unsafe { point(target) },
        unsafe { unit_vector(axis) },
        unsafe { unit_vector(x_dir) },
        hermite_gaussian_option(m, n, waist_mm),
    ) else {
        return TIXEL_ERR;
    };
    unsafe {
        with_geometry_buffer(geometry, buffer, |geometry, buf| {
            tixel_rs_pattern::hermite_gaussian_intensity(
                geometry,
                target,
                axis,
                x_dir,
                option,
                Length::from_mm(wavelength_mm),
                buf,
            );
        })
    }
}

tixel_ffi_abi::export_abi_version!();

#[cfg(test)]
mod tests {
    use super::*;
    use tixel_rs_core::geometry::Tixel;
    use tixel_rs_core::value::{Intensity, Phase};

    fn geometry() -> Geometry {
        Geometry::new(vec![Tixel::default(), Tixel::default()])
    }

    fn phases(geometry: &Geometry, value: Phase) -> PhaseBuffer {
        let mut buffer = Buffer(geometry.phase_buffer());
        for slot in &mut buffer.0 {
            slot.fill(value);
        }
        buffer
    }

    #[test]
    fn focus_matches_the_rust_api() {
        let geometry = geometry();
        let target = [86.0_f32, 66.0, 150.0];
        let mut buffer = phases(&geometry, Phase::ZERO);
        assert_eq!(0, unsafe {
            tixel_pattern_focus(&raw const geometry, target.as_ptr(), 8.5, &raw mut buffer)
        });
        let mut expected = geometry.phase_buffer();
        tixel_rs_pattern::focus(
            &geometry,
            Point3::new(86.0, 66.0, 150.0),
            Length::from_mm(8.5),
            &mut expected,
        );
        assert_eq!(expected, buffer.0);

        let mut out = 0u8;
        let position = geometry[1].position(3);
        let position = [position.x, position.y, position.z];
        assert_eq!(0, unsafe {
            tixel_pattern_focus_transducer(position.as_ptr(), target.as_ptr(), 8.5, &raw mut out)
        });
        assert_eq!(expected[1][3].0, out);
    }

    #[test]
    fn a_buffer_for_another_geometry_is_rejected() {
        let geometry = geometry();
        let target = [0.0_f32, 0.0, 150.0];
        let mut short = Buffer(vec![vec![Phase::ZERO; Tixel::NUM_TRANSDUCERS]]);
        assert_eq!(-1, unsafe {
            tixel_pattern_focus(&raw const geometry, target.as_ptr(), 8.5, &raw mut short)
        });
    }

    #[test]
    fn a_zero_direction_is_rejected() {
        let geometry = geometry();
        let zero = [0.0_f32; 3];
        let point = [0.0_f32, 0.0, 150.0];
        let mut buffer = phases(&geometry, Phase(0x5A));
        let mut out = 0u8;
        assert_eq!(-1, unsafe {
            tixel_pattern_plane(&raw const geometry, zero.as_ptr(), 8.5, &raw mut buffer)
        });
        assert_eq!(-1, unsafe {
            tixel_pattern_bessel(
                &raw const geometry,
                point.as_ptr(),
                zero.as_ptr(),
                0.3,
                8.5,
                &raw mut buffer,
            )
        });
        assert_eq!(-1, unsafe {
            tixel_pattern_bessel_transducer(
                point.as_ptr(),
                point.as_ptr(),
                zero.as_ptr(),
                0.3,
                8.5,
                &raw mut out,
            )
        });
        assert!(buffer.0.iter().flatten().all(|&p| p == Phase(0x5A)));
    }

    #[test]
    fn gaussian_orders_above_the_limit_are_rejected() {
        let target = [0.0_f32, 0.0, 150.0];
        let axis = [0.0_f32, 0.0, 1.0];
        let x_dir = [1.0_f32, 0.0, 0.0];
        let max = tixel_rs_pattern::MAX_GAUSSIAN_ORDER;
        let lg = |p| {
            let mut out = 0u8;
            unsafe {
                tixel_pattern_laguerre_gaussian_phase_transducer(
                    target.as_ptr(),
                    target.as_ptr(),
                    axis.as_ptr(),
                    p,
                    1,
                    10.0,
                    8.5,
                    &raw mut out,
                )
            }
        };
        let hg = |m, n| {
            let mut out = 0u8;
            unsafe {
                tixel_pattern_hermite_gaussian_phase_transducer(
                    target.as_ptr(),
                    target.as_ptr(),
                    axis.as_ptr(),
                    x_dir.as_ptr(),
                    m,
                    n,
                    10.0,
                    8.5,
                    &raw mut out,
                )
            }
        };
        assert_eq!((0, -1, -1), (lg(max), lg(max + 1), lg(u32::MAX)));
        assert_eq!((0, -1, -1), (hg(max, max), hg(max + 1, 0), hg(0, u32::MAX)));
    }

    #[test]
    fn gaussian_beams_reject_invalid_waist_without_writing() {
        let geometry = geometry();
        let target = [0.0_f32, 0.0, 150.0];
        let axis = [0.0_f32, 0.0, 1.0];
        let x_dir = [1.0_f32, 0.0, 0.0];
        for waist_mm in [0.0_f32, -1.0, f32::NAN, f32::INFINITY] {
            let mut intensities = Buffer(geometry.intensity_buffer());
            for slot in &mut intensities.0 {
                slot.fill(Intensity(0x5A));
            }
            let mut phases = phases(&geometry, Phase(0x5A));
            let lg = unsafe {
                tixel_pattern_laguerre_gaussian_intensity(
                    &raw const geometry,
                    target.as_ptr(),
                    axis.as_ptr(),
                    0,
                    1,
                    waist_mm,
                    8.5,
                    &raw mut intensities,
                )
            };
            let hg = unsafe {
                tixel_pattern_hermite_gaussian_phase(
                    &raw const geometry,
                    target.as_ptr(),
                    axis.as_ptr(),
                    x_dir.as_ptr(),
                    1,
                    0,
                    waist_mm,
                    8.5,
                    &raw mut phases,
                )
            };
            assert_eq!((lg, hg), (-1, -1));
            assert!(
                intensities
                    .0
                    .iter()
                    .flatten()
                    .all(|&i| i == Intensity(0x5A))
            );
            assert!(phases.0.iter().flatten().all(|&p| p == Phase(0x5A)));
        }
    }
}
