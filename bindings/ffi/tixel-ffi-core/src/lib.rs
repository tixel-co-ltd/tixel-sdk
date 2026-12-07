use std::ffi::c_char;
use std::time::Duration;

use tixel_ffi_abi::{
    TIXEL_ERR_INVALID_ARGUMENT, TIXEL_OK, drop_handle, handle_ref, into_handle, into_handle_or_err,
    slice_mut, slice_ref, to_ns, write_cstr, write_out,
};
use tixel_protocol::ULTRASOUND_PERIOD;
use tixel_rs_core::geometry::Device;
use tixel_rs_core::protocol::TIXEL_UDP_PORT;
use tixel_rs_core::units::{Hz, rad};
use tixel_rs_core::value::{PULSE_WIDTH_PERIOD, Phase, SamplingConfig, SamplingConfigError};
use tixel_rs_core::{Geometry, Point3, Quaternion, Tixel, UnitQuaternion, params};

const ROTATION_NORM_TOLERANCE: f32 = 1e-3;

#[repr(C)]
pub struct TixelDevice {
    pub origin: [f32; 3],
    pub rotation: [f32; 4],
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_core_geometry_new(
    devices: *const TixelDevice,
    len: usize,
    out_err: *mut c_char,
    out_err_len: usize,
) -> *mut Geometry {
    fn to_tixel(device: &TixelDevice) -> Result<Tixel, String> {
        let rotation = Quaternion::new(
            device.rotation[0],
            device.rotation[1],
            device.rotation[2],
            device.rotation[3],
        );
        let norm = rotation.norm();
        if norm.is_nan() || (norm - 1.0).abs() > ROTATION_NORM_TOLERANCE {
            return Err(format!(
                "`rotation` must be a unit quaternion [w, x, y, z], but its norm is {norm}"
            ));
        }
        Ok(Tixel::new(
            Point3::new(device.origin[0], device.origin[1], device.origin[2]),
            UnitQuaternion::from_quaternion(rotation),
        ))
    }

    let Some(slice) = (unsafe { slice_ref(devices, len) }) else {
        unsafe { write_cstr(out_err, out_err_len, "null devices") };
        return std::ptr::null_mut();
    };

    let devices: Result<Vec<Tixel>, String> = slice.iter().map(to_tixel).collect();
    unsafe { into_handle_or_err(devices.map(Geometry::new), out_err, out_err_len) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_core_geometry_num_devices(geometry: *const Geometry) -> usize {
    let Some(geometry) = (unsafe { handle_ref(geometry) }) else {
        return 0;
    };

    geometry.num_devices()
}

unsafe fn device<'a>(geometry: *const Geometry, dev: usize) -> Option<&'a Device> {
    unsafe { handle_ref(geometry) }?.iter().nth(dev)
}

unsafe fn write_floats<const N: usize>(out: *mut f32, values: [f32; N]) -> Option<()> {
    unsafe { slice_mut(out, N) }?.copy_from_slice(&values);
    Some(())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_core_geometry_center(geometry: *const Geometry, out: *mut f32) {
    if let Some(geometry) = unsafe { handle_ref(geometry) } {
        let center = geometry.center();
        unsafe { write_floats(out, [center.x, center.y, center.z]) };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_core_geometry_num_transducers(geometry: *const Geometry) -> usize {
    let Some(geometry) = (unsafe { handle_ref(geometry) }) else {
        return 0;
    };

    geometry.num_transducers()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_core_device_num_transducers(
    geometry: *const Geometry,
    dev: usize,
) -> usize {
    unsafe { device(geometry, dev) }.map_or(0, Device::num_transducers)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_core_device_idx(geometry: *const Geometry, dev: usize) -> usize {
    unsafe { device(geometry, dev) }.map_or(0, Device::idx)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_core_device_rotation(
    geometry: *const Geometry,
    dev: usize,
    out: *mut f32,
) {
    if let Some(device) = unsafe { device(geometry, dev) } {
        let rotation = device.rotation();
        unsafe { write_floats(out, [rotation.w, rotation.i, rotation.j, rotation.k]) };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_core_device_center(
    geometry: *const Geometry,
    dev: usize,
    out: *mut f32,
) {
    if let Some(device) = unsafe { device(geometry, dev) } {
        let v = device.center();
        unsafe { write_floats(out, [v.x, v.y, v.z]) };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_core_transducer_position(
    geometry: *const Geometry,
    dev: usize,
    tr: usize,
    out: *mut f32,
) -> i32 {
    let Some(device) = (unsafe { device(geometry, dev) }) else {
        return -1;
    };
    if tr >= device.num_transducers() {
        return -1;
    }
    let v = device.position(tr);
    match unsafe { write_floats(out, [v.x, v.y, v.z]) } {
        Some(()) => 0,
        None => -1,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_core_device_positions(
    geometry: *const Geometry,
    dev: usize,
    dst: *mut f32,
    len: usize,
) -> i32 {
    let Some(device) = (unsafe { device(geometry, dev) }) else {
        return TIXEL_ERR_INVALID_ARGUMENT;
    };
    if len != device.num_transducers() * 3 {
        return TIXEL_ERR_INVALID_ARGUMENT;
    }
    let Some(dst) = (unsafe { slice_mut(dst, len) }) else {
        return TIXEL_ERR_INVALID_ARGUMENT;
    };
    for (chunk, p) in dst
        .as_chunks_mut::<3>()
        .0
        .iter_mut()
        .zip(device.positions())
    {
        *chunk = [p.x, p.y, p.z];
    }
    TIXEL_OK
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_core_device_to_local(
    geometry: *const Geometry,
    dev: usize,
    point: *const f32,
    out: *mut f32,
) -> i32 {
    let (Some(device), Some(point)) = (unsafe { device(geometry, dev) }, unsafe {
        slice_ref(point, 3)
    }) else {
        return TIXEL_ERR_INVALID_ARGUMENT;
    };
    let v = device.to_local(Point3::new(point[0], point[1], point[2]));
    match unsafe { write_floats(out, [v.x, v.y, v.z]) } {
        Some(()) => TIXEL_OK,
        None => TIXEL_ERR_INVALID_ARGUMENT,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_core_device_direction_x(
    geometry: *const Geometry,
    dev: usize,
    out: *mut f32,
) {
    if let Some(device) = unsafe { device(geometry, dev) } {
        let v = device.x_direction();
        unsafe { write_floats(out, [v.x, v.y, v.z]) };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_core_device_direction_y(
    geometry: *const Geometry,
    dev: usize,
    out: *mut f32,
) {
    if let Some(device) = unsafe { device(geometry, dev) } {
        let v = device.y_direction();
        unsafe { write_floats(out, [v.x, v.y, v.z]) };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_core_device_direction_axial(
    geometry: *const Geometry,
    dev: usize,
    out: *mut f32,
) {
    if let Some(device) = unsafe { device(geometry, dev) } {
        let v = device.axial_direction();
        unsafe { write_floats(out, [v.x, v.y, v.z]) };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_core_geometry_clone(geometry: *const Geometry) -> *mut Geometry {
    match unsafe { handle_ref(geometry) } {
        Some(geometry) => into_handle(geometry.clone()),
        None => std::ptr::null_mut(),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_core_geometry_free(geometry: *mut Geometry) {
    unsafe { drop_handle(geometry) }
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_core_phase_from_rad(radian: f32) -> u8 {
    Phase::from(radian * rad).0
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_core_params_ultrasound_period_ns() -> u64 {
    to_ns(ULTRASOUND_PERIOD)
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_core_params_ultrasound_freq_hz() -> u32 {
    params::ULTRASOUND_FREQ_HZ
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_core_params_mod_buffer_samples() -> usize {
    params::MOD_BUFFER_SAMPLES
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_core_params_buffer_size_min() -> usize {
    params::BUFFER_SIZE_MIN
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_core_params_emission_max_indices() -> usize {
    params::EMISSION_MAX_INDICES
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_core_params_num_foci_max() -> u8 {
    params::NUM_FOCI_MAX
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_core_params_pulse_width_period() -> u16 {
    PULSE_WIDTH_PERIOD
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_core_params_port() -> u16 {
    TIXEL_UDP_PORT
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_core_params_rotation_norm_tolerance() -> f32 {
    ROTATION_NORM_TOLERANCE
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_core_params_num_transducers() -> usize {
    Tixel::NUM_TRANSDUCERS
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_core_params_grid_x() -> usize {
    Tixel::GRID_X
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_core_params_grid_y() -> usize {
    Tixel::GRID_Y
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_core_params_pitch_mm() -> f32 {
    Tixel::PITCH_MM
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_core_params_device_width_mm() -> f32 {
    Tixel::DEVICE_WIDTH
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_core_params_device_height_mm() -> f32 {
    Tixel::DEVICE_HEIGHT
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_core_params_pwe_table_size() -> usize {
    params::PWE_TABLE_SIZE
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_core_params_output_mask_unity() -> u8 {
    tixel_protocol::OUTPUT_MASK_UNITY
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_core_sampling_config_freq_4k() -> u16 {
    SamplingConfig::FREQ_4K.divide().get()
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_core_sampling_config_freq_40k() -> u16 {
    SamplingConfig::FREQ_40K.divide().get()
}

unsafe fn write_sampling_config(
    config: Result<SamplingConfig, SamplingConfigError>,
    out: *mut u16,
    out_err: *mut c_char,
    out_err_len: usize,
) -> i32 {
    match config {
        Ok(config) => unsafe { write_out(out, config.divide().get()) },
        Err(e) => {
            unsafe { write_cstr(out_err, out_err_len, &e.to_string()) };
            TIXEL_ERR_INVALID_ARGUMENT
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_core_sampling_config_from_freq(
    hz: f32,
    out: *mut u16,
    out_err: *mut c_char,
    out_err_len: usize,
) -> i32 {
    unsafe {
        write_sampling_config(
            SamplingConfig::from_freq(hz * Hz),
            out,
            out_err,
            out_err_len,
        )
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_core_sampling_config_from_period(
    nanos: u64,
    out: *mut u16,
    out_err: *mut c_char,
    out_err_len: usize,
) -> i32 {
    unsafe {
        write_sampling_config(
            SamplingConfig::from_period(Duration::from_nanos(nanos)),
            out,
            out_err,
            out_err_len,
        )
    }
}

tixel_ffi_abi::export_abi_version!();

#[cfg(test)]
mod tests {
    use super::*;

    fn message(err: &[c_char]) -> String {
        unsafe { std::ffi::CStr::from_ptr(err.as_ptr()) }
            .to_string_lossy()
            .into_owned()
    }

    fn device(rotation: [f32; 4]) -> TixelDevice {
        TixelDevice {
            origin: [1.0, 2.0, 3.0],
            rotation,
        }
    }

    #[test]
    fn a_rotation_outside_the_layout_tolerance_is_rejected() {
        for rotation in [
            [0.0, 0.0, 0.0, 0.0],
            [2.0, 0.0, 0.0, 0.0],
            [1.0 + 2.0 * ROTATION_NORM_TOLERANCE, 0.0, 0.0, 0.0],
            [f32::NAN, 0.0, 0.0, 0.0],
        ] {
            let mut err = [0 as c_char; 256];
            let devices = [device(rotation)];
            let handle = unsafe {
                tixel_core_geometry_new(devices.as_ptr(), 1, err.as_mut_ptr(), err.len())
            };
            assert!(handle.is_null(), "{rotation:?}");
            assert!(message(&err).contains("unit quaternion"), "{rotation:?}");
        }
    }

    #[test]
    fn a_rotation_within_the_layout_tolerance_is_accepted() {
        let mut err = [0 as c_char; 256];
        let devices = [device([1.0 + ROTATION_NORM_TOLERANCE / 2.0, 0.0, 0.0, 0.0])];
        let handle =
            unsafe { tixel_core_geometry_new(devices.as_ptr(), 1, err.as_mut_ptr(), err.len()) };
        assert!(!handle.is_null());
        unsafe { tixel_core_geometry_free(handle) };
    }

    #[test]
    fn positions_are_copied_in_transducer_order() {
        let geometry = Geometry::new(vec![Tixel::default()]);
        let mut dst = vec![0f32; Tixel::NUM_TRANSDUCERS * 3];
        assert_eq!(TIXEL_OK, unsafe {
            tixel_core_device_positions(&raw const geometry, 0, dst.as_mut_ptr(), dst.len())
        });
        for (chunk, p) in dst.as_chunks::<3>().0.iter().zip(geometry[0].positions()) {
            assert_eq!(*chunk, [p.x, p.y, p.z]);
        }
        assert_eq!(TIXEL_ERR_INVALID_ARGUMENT, unsafe {
            tixel_core_device_positions(&raw const geometry, 0, dst.as_mut_ptr(), dst.len() - 1)
        });
        assert_eq!(TIXEL_ERR_INVALID_ARGUMENT, unsafe {
            tixel_core_device_positions(&raw const geometry, 1, dst.as_mut_ptr(), dst.len())
        });
    }

    #[test]
    fn to_local_follows_the_device() {
        let geometry = Geometry::new(vec![Tixel::new(
            Point3::new(10.0, 20.0, 30.0),
            UnitQuaternion::identity(),
        )]);
        let point = [11.0f32, 22.0, 33.0];
        let mut out = [0f32; 3];
        assert_eq!(TIXEL_OK, unsafe {
            tixel_core_device_to_local(&raw const geometry, 0, point.as_ptr(), out.as_mut_ptr())
        });
        let expected = geometry[0].to_local(Point3::new(11.0, 22.0, 33.0));
        assert_eq!(out, [expected.x, expected.y, expected.z]);
    }

    #[test]
    fn phase_from_rad_uses_the_rust_rounding() {
        for value in [
            -10.0f32,
            -0.01,
            0.0,
            0.012_271_85,
            1.0,
            std::f32::consts::PI,
            6.2,
            100.0,
        ] {
            assert_eq!(Phase::from(value * rad).0, tixel_core_phase_from_rad(value));
        }
    }

    #[test]
    fn a_sampling_config_is_built_from_a_frequency_or_reports_the_rust_message() {
        let mut err = [0 as c_char; 256];
        let mut out = 0u16;

        assert_eq!(TIXEL_OK, unsafe {
            tixel_core_sampling_config_from_freq(4000.0, &raw mut out, err.as_mut_ptr(), err.len())
        });
        assert_eq!(10, out);

        assert_eq!(TIXEL_ERR_INVALID_ARGUMENT, unsafe {
            tixel_core_sampling_config_from_freq(4001.0, &raw mut out, err.as_mut_ptr(), err.len())
        });
        assert!(message(&err).contains("must divide the ultrasound frequency"));

        assert_eq!(TIXEL_OK, unsafe {
            tixel_core_sampling_config_from_period(
                250_000,
                &raw mut out,
                err.as_mut_ptr(),
                err.len(),
            )
        });
        assert_eq!(10, out);
        assert_eq!(TIXEL_ERR_INVALID_ARGUMENT, unsafe {
            tixel_core_sampling_config_from_period(
                250_001,
                &raw mut out,
                err.as_mut_ptr(),
                err.len(),
            )
        });
        assert_eq!(10, tixel_core_sampling_config_freq_4k());
        assert_eq!(1, tixel_core_sampling_config_freq_40k());
    }

    #[test]
    fn params_match_the_rust_constants() {
        assert_eq!(
            to_ns(ULTRASOUND_PERIOD),
            tixel_core_params_ultrasound_period_ns()
        );
        assert_eq!(
            params::ULTRASOUND_FREQ_HZ,
            tixel_core_params_ultrasound_freq_hz()
        );
        assert_eq!(Tixel::NUM_TRANSDUCERS, tixel_core_params_num_transducers());
        assert_eq!(TIXEL_UDP_PORT, tixel_core_params_port());
        assert_eq!(params::PWE_TABLE_SIZE, tixel_core_params_pwe_table_size());
        assert_eq!(
            ROTATION_NORM_TOLERANCE.to_bits(),
            tixel_core_params_rotation_norm_tolerance().to_bits()
        );
    }
}
