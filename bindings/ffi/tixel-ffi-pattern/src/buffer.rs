use tixel_ffi_abi::{
    Buffer, IntensityBuffer, PhaseBuffer, TIXEL_ERR, TIXEL_OK, drop_handle, handle_mut, handle_ref,
    into_handle, slice_mut, slice_ref,
};
use tixel_rs_core::Geometry;
use tixel_rs_core::geometry::Tixel;
use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout};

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
        return TIXEL_ERR;
    };
    let Some(out) = (unsafe { slice_mut(out, size_of::<T>()) }) else {
        return TIXEL_ERR;
    };
    out.copy_from_slice(value.as_bytes());
    TIXEL_OK
}

unsafe fn buffer_set<T: FromBytes + IntoBytes + Immutable + KnownLayout>(
    buffer: *mut Buffer<T>,
    dev: usize,
    tr: usize,
    value: *const u8,
) -> i32 {
    let Some(value) = (unsafe { elements::<T>(value, 1) }) else {
        return TIXEL_ERR;
    };
    let Some(slot) = (unsafe { handle_mut(buffer) })
        .and_then(|buffer| buffer.0.get_mut(dev))
        .and_then(|slot| slot.get_mut(tr))
    else {
        return TIXEL_ERR;
    };
    slot.as_mut_bytes().copy_from_slice(value[0].as_bytes());
    TIXEL_OK
}

unsafe fn buffer_copy_to<T: IntoBytes + Immutable>(
    buffer: *const Buffer<T>,
    dst: *mut u8,
    count: usize,
) -> i32 {
    let Some(buffer) = (unsafe { handle_ref(buffer) }) else {
        return TIXEL_ERR;
    };
    if count != buffer.0.iter().map(Vec::len).sum::<usize>() {
        return TIXEL_ERR;
    }
    let Some(dst) = (unsafe { slice_mut(dst, count * size_of::<T>()) }) else {
        return TIXEL_ERR;
    };
    let mut rest = dst;
    for device in &buffer.0 {
        let (head, tail) = rest.split_at_mut(device.as_bytes().len());
        head.copy_from_slice(device.as_bytes());
        rest = tail;
    }
    TIXEL_OK
}

unsafe fn buffer_copy_from<T: FromBytes + IntoBytes + Immutable>(
    buffer: *mut Buffer<T>,
    src: *const u8,
    count: usize,
) -> i32 {
    let Some(buffer) = (unsafe { handle_mut(buffer) }) else {
        return TIXEL_ERR;
    };
    if count != buffer.0.iter().map(Vec::len).sum::<usize>() {
        return TIXEL_ERR;
    }
    let Some(src) = (unsafe { slice_ref(src, count * size_of::<T>()) }) else {
        return TIXEL_ERR;
    };
    let mut rest = src;
    for device in &mut buffer.0 {
        let (head, tail) = rest.split_at(device.as_bytes().len());
        device.as_mut_bytes().copy_from_slice(head);
        rest = tail;
    }
    TIXEL_OK
}

macro_rules! buffer_api {
    ($ty:ty, $geometry:ident, $make:ident, $from_array:ident, $num_devices:ident, $num_transducers:ident, $get:ident, $set:ident, $copy_to:ident, $copy_from:ident, $free:ident) => {
        #[unsafe(no_mangle)]
        pub(crate) unsafe extern "C" fn $geometry(geometry: *const Geometry) -> *mut $ty {
            let Some(geometry) = (unsafe { handle_ref(geometry) }) else {
                return std::ptr::null_mut();
            };
            into_handle(Buffer(geometry.$make()))
        }

        #[unsafe(no_mangle)]
        pub(crate) unsafe extern "C" fn $from_array(
            src: *const u8,
            num_devices: usize,
        ) -> *mut $ty {
            unsafe { buffer_from_array(src, num_devices) }
        }

        #[unsafe(no_mangle)]
        pub(crate) unsafe extern "C" fn $num_devices(buffer: *const $ty) -> usize {
            unsafe { handle_ref(buffer) }.map_or(0, |buffer| buffer.0.len())
        }

        #[unsafe(no_mangle)]
        pub(crate) unsafe extern "C" fn $num_transducers(buffer: *const $ty, dev: usize) -> usize {
            unsafe { handle_ref(buffer) }
                .and_then(|buffer| buffer.0.get(dev))
                .map_or(0, Vec::len)
        }

        #[unsafe(no_mangle)]
        pub(crate) unsafe extern "C" fn $get(
            buffer: *const $ty,
            dev: usize,
            tr: usize,
            out: *mut u8,
        ) -> i32 {
            unsafe { buffer_get(buffer, dev, tr, out) }
        }

        #[unsafe(no_mangle)]
        pub(crate) unsafe extern "C" fn $set(
            buffer: *mut $ty,
            dev: usize,
            tr: usize,
            value: *const u8,
        ) -> i32 {
            unsafe { buffer_set(buffer, dev, tr, value) }
        }

        #[unsafe(no_mangle)]
        pub(crate) unsafe extern "C" fn $copy_to(
            buffer: *const $ty,
            dst: *mut u8,
            len: usize,
        ) -> i32 {
            unsafe { buffer_copy_to(buffer, dst, len) }
        }

        #[unsafe(no_mangle)]
        pub(crate) unsafe extern "C" fn $copy_from(
            buffer: *mut $ty,
            src: *const u8,
            len: usize,
        ) -> i32 {
            unsafe { buffer_copy_from(buffer, src, len) }
        }

        #[unsafe(no_mangle)]
        pub(crate) unsafe extern "C" fn $free(buffer: *mut $ty) {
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
}
