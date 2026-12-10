use tixel_ffi_abi::{
    Buffer, IntensityBuffer, PhaseBuffer, drop_handle, handle_mut, handle_ref, into_handle,
    slice_mut, slice_ref,
};
use tixel_rs_core::geometry::Tixel;
use tixel_rs_core::{Angle, Geometry, Length, Point3, UnitVector3, Vector3, Velocity};
use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout};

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

unsafe fn elements<'a, T: FromBytes + Immutable + KnownLayout>(
    src: *const u8,
    count: usize,
) -> Option<&'a [T]> {
    let bytes = unsafe { slice_ref(src, count.checked_mul(size_of::<T>())?) }?;
    <[T]>::ref_from_bytes(bytes).ok()
}

unsafe fn buffer_from_array<T: FromBytes + Immutable + KnownLayout + Clone>(
    src: *const u8,
    num_devices: usize,
) -> *mut Buffer<T> {
    let Some(values) = num_devices
        .checked_mul(Tixel::NUM_TRANSDUCERS)
        .and_then(|count| unsafe { elements::<T>(src, count) })
    else {
        return std::ptr::null_mut();
    };
    let buffer = values
        .as_chunks::<{ Tixel::NUM_TRANSDUCERS }>()
        .0
        .iter()
        .map(|device| device.to_vec())
        .collect();
    into_handle(Buffer(buffer))
}

unsafe fn buffer_num_devices<T>(buffer: *const Buffer<T>) -> usize {
    unsafe { handle_ref(buffer) }.map_or(0, |buffer| buffer.0.len())
}

unsafe fn buffer_num_transducers<T>(buffer: *const Buffer<T>, dev: usize) -> usize {
    unsafe { handle_ref(buffer) }
        .and_then(|buffer| buffer.0.get(dev))
        .map_or(0, Vec::len)
}

unsafe fn buffer_get<T: IntoBytes + Immutable>(
    buffer: *const Buffer<T>,
    dev: usize,
    tr: usize,
    out: *mut u8,
) -> i32 {
    let Some(value) = (unsafe { handle_ref(buffer) })
        .and_then(|buffer| buffer.0.get(dev))
        .and_then(|slot| slot.get(tr))
    else {
        return -1;
    };
    let Some(out) = (unsafe { slice_mut(out, size_of::<T>()) }) else {
        return -1;
    };
    out.copy_from_slice(value.as_bytes());
    0
}

unsafe fn buffer_set<T: FromBytes + IntoBytes + Immutable + KnownLayout>(
    buffer: *mut Buffer<T>,
    dev: usize,
    tr: usize,
    value: *const u8,
) -> i32 {
    let Some(value) = (unsafe { elements::<T>(value, 1) }) else {
        return -1;
    };
    let Some(slot) = (unsafe { handle_mut(buffer) })
        .and_then(|buffer| buffer.0.get_mut(dev))
        .and_then(|slot| slot.get_mut(tr))
    else {
        return -1;
    };
    slot.as_mut_bytes().copy_from_slice(value[0].as_bytes());
    0
}

unsafe fn buffer_copy_to<T: IntoBytes + Immutable>(
    buffer: *const Buffer<T>,
    dst: *mut u8,
    count: usize,
) -> i32 {
    let Some(buffer) = (unsafe { handle_ref(buffer) }) else {
        return -1;
    };
    if count != buffer.0.iter().map(Vec::len).sum::<usize>() {
        return -1;
    }
    let Some(dst) = (unsafe { slice_mut(dst, count * size_of::<T>()) }) else {
        return -1;
    };
    let mut rest = dst;
    for device in &buffer.0 {
        let (head, tail) = rest.split_at_mut(device.as_bytes().len());
        head.copy_from_slice(device.as_bytes());
        rest = tail;
    }
    0
}

unsafe fn buffer_copy_from<T: FromBytes + IntoBytes + Immutable>(
    buffer: *mut Buffer<T>,
    src: *const u8,
    count: usize,
) -> i32 {
    let Some(buffer) = (unsafe { handle_mut(buffer) }) else {
        return -1;
    };
    if count != buffer.0.iter().map(Vec::len).sum::<usize>() {
        return -1;
    }
    let Some(src) = (unsafe { slice_ref(src, count * size_of::<T>()) }) else {
        return -1;
    };
    let mut rest = src;
    for device in &mut buffer.0 {
        let (head, tail) = rest.split_at(device.as_bytes().len());
        device.as_mut_bytes().copy_from_slice(head);
        rest = tail;
    }
    0
}

macro_rules! buffer_api {
    ($ty:ty, $geometry:ident, $make:ident, $from_array:ident, $num_devices:ident, $num_transducers:ident, $get:ident, $set:ident, $copy_to:ident, $copy_from:ident, $free:ident) => {
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $geometry(geometry: *const Geometry) -> *mut $ty {
            let Some(geometry) = (unsafe { handle_ref(geometry) }) else {
                return std::ptr::null_mut();
            };
            into_handle(Buffer(geometry.$make()))
        }

        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $from_array(src: *const u8, num_devices: usize) -> *mut $ty {
            unsafe { buffer_from_array(src, num_devices) }
        }

        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $num_devices(buffer: *const $ty) -> usize {
            unsafe { buffer_num_devices(buffer) }
        }

        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $num_transducers(buffer: *const $ty, dev: usize) -> usize {
            unsafe { buffer_num_transducers(buffer, dev) }
        }

        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $get(
            buffer: *const $ty,
            dev: usize,
            tr: usize,
            out: *mut u8,
        ) -> i32 {
            unsafe { buffer_get(buffer, dev, tr, out) }
        }

        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $set(
            buffer: *mut $ty,
            dev: usize,
            tr: usize,
            value: *const u8,
        ) -> i32 {
            unsafe { buffer_set(buffer, dev, tr, value) }
        }

        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $copy_to(buffer: *const $ty, dst: *mut u8, len: usize) -> i32 {
            unsafe { buffer_copy_to(buffer, dst, len) }
        }

        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $copy_from(buffer: *mut $ty, src: *const u8, len: usize) -> i32 {
            unsafe { buffer_copy_from(buffer, src, len) }
        }

        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $free(buffer: *mut $ty) {
            unsafe { drop_handle(buffer) }
        }
    };
}

buffer_api!(
    PhaseBuffer,
    tixel_core_geometry_phase_buffer,
    phase_buffer,
    tixel_phase_buffer_from_array,
    tixel_phase_buffer_num_devices,
    tixel_phase_buffer_num_transducers,
    tixel_phase_buffer_get,
    tixel_phase_buffer_set,
    tixel_phase_buffer_copy_to,
    tixel_phase_buffer_copy_from,
    tixel_phase_buffer_free
);

buffer_api!(
    IntensityBuffer,
    tixel_core_geometry_intensity_buffer,
    intensity_buffer,
    tixel_intensity_buffer_from_array,
    tixel_intensity_buffer_num_devices,
    tixel_intensity_buffer_num_transducers,
    tixel_intensity_buffer_get,
    tixel_intensity_buffer_set,
    tixel_intensity_buffer_copy_to,
    tixel_intensity_buffer_copy_from,
    tixel_intensity_buffer_free
);

unsafe fn with_geometry_buffer<T>(
    geometry: *const Geometry,
    buffer: *mut Buffer<T>,
    f: impl FnOnce(&Geometry, &mut [Vec<T>]),
) -> i32 {
    let (Some(geometry), Some(buffer)) = (unsafe { handle_ref(geometry) }, unsafe {
        handle_mut(buffer)
    }) else {
        return -1;
    };
    if buffer.0.len() != geometry.num_devices() {
        return -1;
    }
    f(geometry, &mut buffer.0);
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_pattern_focus(
    geometry: *const Geometry,
    target: *const f32,
    wavelength_mm: f32,
    buffer: *mut PhaseBuffer,
) -> i32 {
    let Some(target) = (unsafe { point(target) }) else {
        return -1;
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
        return -1;
    };
    let Some(out) = (unsafe { out.as_mut() }) else {
        return -1;
    };
    *out = tixel_rs_pattern::focus_transducer(position, target, Length::from_mm(wavelength_mm)).0;
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_pattern_plane(
    geometry: *const Geometry,
    dir: *const f32,
    wavelength_mm: f32,
    buffer: *mut PhaseBuffer,
) -> i32 {
    let Some(dir) = (unsafe { unit_vector(dir) }) else {
        return -1;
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
        return -1;
    };
    let Some(out) = (unsafe { out.as_mut() }) else {
        return -1;
    };
    *out = tixel_rs_pattern::plane_transducer(position, dir, Length::from_mm(wavelength_mm)).0;
    0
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
        return -1;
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
        return -1;
    };
    let Some(out) = (unsafe { out.as_mut() }) else {
        return -1;
    };
    *out = tixel_rs_pattern::bessel_transducer(
        position,
        apex,
        dir,
        Angle::from_rad(theta_rad),
        Length::from_mm(wavelength_mm),
    )
    .0;
    0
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
        return -1;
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
        return -1;
    };
    let Some(out) = (unsafe { out.as_mut() }) else {
        return -1;
    };
    *out = tixel_rs_pattern::laguerre_gaussian_phase_transducer(
        position,
        target,
        axis,
        option,
        Length::from_mm(wavelength_mm),
    )
    .0;
    0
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
        return -1;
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
        return -1;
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
        return -1;
    };
    let Some(out) = (unsafe { out.as_mut() }) else {
        return -1;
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
    0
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
        return -1;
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
    fn copy_to_flattens_every_device_in_order() {
        let geometry = geometry();
        let mut buffer = Buffer(geometry.intensity_buffer());
        for slot in &mut buffer.0 {
            slot.fill(Intensity::MIN);
        }
        buffer.0[0][0] = Intensity(3);
        buffer.0[1][0] = Intensity(2);
        let total = geometry.num_transducers();
        let mut dst = vec![0xFFu8; total];
        assert_eq!(0, unsafe {
            tixel_intensity_buffer_copy_to(&raw const buffer, dst.as_mut_ptr(), total)
        });
        assert_eq!(3, dst[0]);
        assert_eq!(2, dst[geometry[0].num_transducers()]);
        assert_eq!(2, dst.iter().filter(|&&v| v != 0).count());
        assert_eq!(-1, unsafe {
            tixel_intensity_buffer_copy_to(&raw const buffer, dst.as_mut_ptr(), total - 1)
        });
    }

    #[test]
    fn copy_from_fills_every_device_in_order_or_nothing() {
        let geometry = geometry();
        let mut buffer = phases(&geometry, Phase::ZERO);
        let total = geometry.num_transducers();
        let src: Vec<u8> = (0..total).map(|i| u8::try_from(i % 256).unwrap()).collect();
        assert_eq!(0, unsafe {
            tixel_phase_buffer_copy_from(&raw mut buffer, src.as_ptr(), total)
        });
        assert_eq!(Phase(1), buffer.0[0][1]);
        assert_eq!(
            Phase(u8::try_from(Tixel::NUM_TRANSDUCERS % 256).unwrap()),
            buffer.0[1][0]
        );
        let untouched = buffer.0.clone();
        assert_eq!(-1, unsafe {
            tixel_phase_buffer_copy_from(&raw mut buffer, src.as_ptr(), total - 1)
        });
        assert_eq!(-1, unsafe {
            tixel_phase_buffer_copy_from(&raw mut buffer, std::ptr::null(), total)
        });
        assert_eq!(untouched, buffer.0);
    }

    #[test]
    fn get_and_set_address_one_element() {
        let geometry = geometry();
        let mut buffer = Buffer(geometry.intensity_buffer());
        let value = 7u8;
        assert_eq!(0, unsafe {
            tixel_intensity_buffer_set(&raw mut buffer, 1, 5, &raw const value)
        });
        let mut out = 0u8;
        assert_eq!(0, unsafe {
            tixel_intensity_buffer_get(&raw const buffer, 1, 5, &raw mut out)
        });
        assert_eq!(value, out);
        assert_eq!(-1, unsafe {
            tixel_intensity_buffer_get(&raw const buffer, 1, Tixel::NUM_TRANSDUCERS, &raw mut out)
        });
        assert_eq!(-1, unsafe {
            tixel_intensity_buffer_set(&raw mut buffer, 2, 0, &raw const value)
        });
    }

    #[test]
    fn a_new_intensity_buffer_is_full_scale() {
        let geometry = geometry();
        let buffer = unsafe { tixel_core_geometry_intensity_buffer(&raw const geometry) };
        let mut out = 0u8;
        assert_eq!(0, unsafe {
            tixel_intensity_buffer_get(buffer, 1, 3, &raw mut out)
        });
        assert_eq!(Intensity::MAX.0, out);
        unsafe { tixel_intensity_buffer_free(buffer) };
    }

    #[test]
    fn from_array_splits_by_device() {
        let src: Vec<u8> = (0..Tixel::NUM_TRANSDUCERS * 2)
            .map(|i| u8::try_from(i % 256).unwrap())
            .collect();
        let buffer = unsafe { tixel_phase_buffer_from_array(src.as_ptr(), 2) };
        assert_eq!(2, unsafe { tixel_phase_buffer_num_devices(buffer) });
        assert_eq!(Tixel::NUM_TRANSDUCERS, unsafe {
            tixel_phase_buffer_num_transducers(buffer, 1)
        });
        let mut out = 0u8;
        assert_eq!(0, unsafe {
            tixel_phase_buffer_get(buffer, 1, 0, &raw mut out)
        });
        assert_eq!(u8::try_from(Tixel::NUM_TRANSDUCERS % 256).unwrap(), out);
        unsafe { tixel_phase_buffer_free(buffer) };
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
