use std::ffi::{c_char, c_void};
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use tixel_ffi_abi::{
    ModulationBuffer, TIXEL_ERR, TIXEL_ERR_ABORTED, TIXEL_ERR_INVALID_ARGUMENT, TIXEL_OK,
    drop_handle, handle_ref, into_handle, to_ns,
};
use tixel_rs::commands::{FixedCompletionTime, FociStmOption, PWE_TABLE_SIZE};
use tixel_rs::geometry::Tixel;
use tixel_rs::protocol::Tag;
use tixel_rs::value::{Intensity, Phase, PulseWidth};
use tixel_rs::{Error, FirmwareConfig, Frames, Geometry, Interface, TransportOption};
use tixel_rs_firmware_emulator::UdpEmulator;

use crate::client::{
    ClientHandle, CompletionCallback, CompletionCtx, TixelRequest, spawn_completion,
    tixel_cancel_token_cancel, tixel_cancel_token_free, tixel_cancel_token_new, tixel_client_free,
    tixel_client_num_devices, tixel_client_open, tixel_client_send, tixel_client_send_request,
    tixel_client_submit,
};
use crate::command::{
    OwnedCommand, tixel_command_each, tixel_command_sequence, tixel_frames_encode_into,
    tixel_frames_free, tixel_frames_new, tixel_frames_num_frames, tixel_op_free,
};
use crate::firmware::{TixelFirmwareConfig, TixelFirmwareVersion, tixel_firmware_config_default};
use crate::op::{
    TixelStmControlPoint, tixel_foci_stm_option_default_sound_speed,
    tixel_op_activate_modulation_bank, tixel_op_activate_pattern_bank, tixel_op_foci_stm,
    tixel_op_modulation, tixel_op_pattern, tixel_op_pattern_stm, tixel_op_set_pulse_width_table,
    tixel_op_set_silencer_disable, tixel_op_set_silencer_update_rate,
    tixel_op_write_modulation_buffer, tixel_op_write_pattern_intensity,
    tixel_op_write_pattern_phase, tixel_pulse_width_from_duty, tixel_pulse_width_new,
    tixel_silencer_default_completion_time,
};
use crate::reply::{
    tixel_reply_firmware_version, tixel_reply_free, tixel_reply_heartbeat, tixel_reply_len,
};
use crate::udp;
use tixel_binding_rt::Reply;

extern "C" fn report_code(
    code: i32,
    _value: *mut c_void,
    _message: *const c_char,
    user_data: *mut c_void,
) {
    let done = unsafe { Box::from_raw(user_data.cast::<Sender<i32>>()) };
    let _ = done.send(code);
}

type Completion = (i32, usize, String);

extern "C" fn report(
    code: i32,
    value: *mut c_void,
    message: *const c_char,
    user_data: *mut c_void,
) {
    let done = unsafe { Box::from_raw(user_data.cast::<Sender<Completion>>()) };
    let message = if message.is_null() {
        String::new()
    } else {
        unsafe { std::ffi::CStr::from_ptr(message) }
            .to_string_lossy()
            .into_owned()
    };
    let _ = done.send((code, value as usize, message));
}

fn wait(call: impl FnOnce(CompletionCallback, *mut c_void)) -> Completion {
    let (done, finished) = channel();
    call(Some(report), Box::into_raw(Box::new(done)).cast());
    finished.recv().unwrap()
}

fn submit(client: *const ClientHandle, frames: *const Arc<Frames>) -> [Completion; 2] {
    let (submitted, submitted_done) = channel::<Completion>();
    let (replied, replied_done) = channel::<Completion>();
    unsafe {
        tixel_client_submit(
            client,
            -1,
            frames,
            std::ptr::null(),
            Some(report),
            Box::into_raw(Box::new(submitted)).cast(),
            Some(report),
            Box::into_raw(Box::new(replied)).cast(),
        );
    }
    [submitted_done.recv().unwrap(), replied_done.recv().unwrap()]
}

fn request(kind: u8) -> TixelRequest {
    TixelRequest {
        kind,
        enabled: false,
        config: tixel_rs::FirmwareConfig::default().into(),
    }
}

fn read(client: *const ClientHandle, device: i32, kind: u8) -> (i32, *mut Reply, String) {
    let (code, reply, message) = wait(|cb, user_data| unsafe {
        tixel_client_send_request(
            client,
            device,
            request(kind),
            std::ptr::null(),
            cb,
            user_data,
        );
    });
    (code, reply as *mut Reply, message)
}

fn check_reads(client: *const ClientHandle) {
    for (device, kind, len) in [(-1, 0, 2), (1, 0, 1), (-1, 2, 2), (-1, 3, 2), (-1, 4, 2)] {
        let (code, reply, message) = read(client, device, kind);
        assert_eq!(TIXEL_OK, code, "{message}");
        assert_eq!(len, unsafe { tixel_reply_len(reply) });
        unsafe { tixel_reply_free(reply) };
    }

    let (_, reply, _) = read(client, 1, 0);
    let mut version = TixelFirmwareVersion {
        major: 0,
        minor: 0,
        patch: 0,
    };
    assert_eq!(TIXEL_OK, unsafe {
        tixel_reply_firmware_version(reply, 0, &raw mut version)
    });
    assert_eq!(TIXEL_ERR_INVALID_ARGUMENT, unsafe {
        tixel_reply_firmware_version(reply, 1, &raw mut version)
    });
    unsafe { tixel_reply_free(reply) };

    let (_, reply, _) = read(client, -1, 2);
    let mut health = TIXEL_ERR;
    assert_eq!(TIXEL_OK, unsafe {
        tixel_reply_heartbeat(reply, 0, &raw mut health, std::ptr::null_mut(), 0)
    });
    assert_eq!(TIXEL_OK, health);
    unsafe { tixel_reply_free(reply) };

    for (device, kind) in [(-1, 5), (-1, 8), (0, 8), (0, 6), (-1, 7), (-1, 9)] {
        let (code, reply, message) = read(client, device, kind);
        assert_eq!((TIXEL_OK, true), (code, reply.is_null()), "{message}");
    }

    for (device, kind) in [(2, 0), (-1, 10), (0, 7), (0, 9)] {
        let (code, _, _) = read(client, device, kind);
        assert_eq!(TIXEL_ERR_INVALID_ARGUMENT, code);
    }
}

#[test]
fn a_cancelled_task_completes_as_aborted() {
    let token = tixel_cancel_token_new();
    let (done, finished) = channel();
    let ctx = CompletionCtx::new(Some(report_code), Box::into_raw(Box::new(done)).cast()).unwrap();
    unsafe {
        spawn_completion(
            ctx,
            token,
            std::future::pending::<Result<(), Error>>(),
            |()| std::ptr::null_mut(),
        );
        tixel_cancel_token_cancel(token);
        tixel_cancel_token_free(token);
    }
    assert_eq!(finished.recv(), Ok(TIXEL_ERR_ABORTED));
}

#[test]
fn a_token_cancelled_before_the_call_aborts_it() {
    let token = tixel_cancel_token_new();
    unsafe { tixel_cancel_token_cancel(token) };
    let (done, finished) = channel();
    let ctx = CompletionCtx::new(Some(report_code), Box::into_raw(Box::new(done)).cast()).unwrap();
    unsafe {
        spawn_completion(
            ctx,
            token,
            std::future::pending::<Result<(), Error>>(),
            |()| std::ptr::null_mut(),
        );
        tixel_cancel_token_free(token);
    }
    assert_eq!(finished.recv(), Ok(TIXEL_ERR_ABORTED));
}

#[test]
fn a_freed_token_does_not_cancel() {
    let token = tixel_cancel_token_new();
    let (done, finished) = channel();
    let ctx = CompletionCtx::new(Some(report_code), Box::into_raw(Box::new(done)).cast()).unwrap();
    let (release, released) = tokio::sync::oneshot::channel::<()>();
    unsafe {
        spawn_completion(
            ctx,
            token,
            async move {
                let _ = released.await;
                Ok(())
            },
            |()| std::ptr::null_mut(),
        );
        tixel_cancel_token_free(token);
    }
    let _ = release.send(());
    assert_eq!(finished.recv(), Ok(TIXEL_OK));
}

fn geometry_of(num_devices: usize) -> *mut Geometry {
    into_handle(Geometry::new(vec![Tixel::default(); num_devices]))
}

fn encode(
    geometry: *const Geometry,
    command: *mut OwnedCommand,
) -> Result<*mut Arc<Frames>, (i32, String)> {
    let frames = tixel_frames_new();
    let mut err = [0 as c_char; 128];
    let code =
        unsafe { tixel_frames_encode_into(frames, geometry, command, err.as_mut_ptr(), err.len()) };
    if code == TIXEL_OK {
        return Ok(frames);
    }
    unsafe { tixel_frames_free(frames) };
    Err((
        code,
        unsafe { std::ffi::CStr::from_ptr(err.as_ptr()) }
            .to_string_lossy()
            .into_owned(),
    ))
}

fn num_frames_of(geometry: *const Geometry, command: *mut OwnedCommand) -> usize {
    let frames = encode(geometry, command).unwrap();
    let len = unsafe { tixel_frames_num_frames(frames) };
    unsafe { tixel_frames_free(frames) };
    len
}

fn encode_error(geometry: *const Geometry, command: *mut OwnedCommand) -> String {
    let (_, message) = encode(geometry, command).unwrap_err();
    unsafe { tixel_op_free(command) };
    message
}

fn single() -> *mut OwnedCommand {
    tixel_op_activate_pattern_bank(0, 0)
}

fn modulation_buffer() -> ModulationBuffer {
    ModulationBuffer(vec![0xFF; 2])
}

#[test]
fn unknown_enum_discriminants_are_rejected() {
    let buffer = modulation_buffer();
    assert!(tixel_op_activate_pattern_bank(2, 0).is_null());
    assert!(tixel_op_activate_pattern_bank(0, 3).is_null());
    assert!(tixel_op_activate_modulation_bank(2, 0).is_null());
    assert!(unsafe { tixel_op_modulation(0, 0, &raw const buffer, 0, 0) }.is_null());
    assert!(tixel_op_set_silencer_update_rate(0, 1).is_null());
    let geometry = Geometry::new(vec![Tixel::default()]);
    let phases = tixel_ffi_abi::Buffer(geometry.phase_buffer());
    let intensities = tixel_ffi_abi::Buffer(geometry.intensity_buffer());
    assert!(
        unsafe { tixel_op_pattern(0, &raw const phases, &raw const intensities, 0, 2) }.is_null()
    );
    assert!(unsafe { tixel_op_write_pattern_phase(2, 0, &raw const phases) }.is_null());
    assert!(unsafe { tixel_op_write_pattern_intensity(2, 0, &raw const intensities) }.is_null());
}

#[test]
fn a_pattern_stm_with_mismatched_sample_counts_fails_to_encode() {
    let geometry = geometry_of(1);
    let phases = tixel_ffi_abi::Buffer(unsafe { &*geometry }.phase_buffer());
    let intensities = tixel_ffi_abi::Buffer(unsafe { &*geometry }.intensity_buffer());
    let phase_samples = [&raw const phases, &raw const phases];
    let intensity_samples = [&raw const intensities];
    let command = unsafe {
        tixel_op_pattern_stm(
            10,
            phase_samples.as_ptr(),
            phase_samples.len(),
            intensity_samples.as_ptr(),
            intensity_samples.len(),
            0,
            0,
            0,
            0,
        )
    };
    assert!(!command.is_null());
    assert_eq!(
        tixel_rs::Error::from(tixel_rs::PayloadError::PatternStmLengthMismatch {
            phases: 2,
            intensities: 1
        })
        .to_string(),
        encode_error(geometry, command)
    );
    unsafe { drop_handle(geometry) };
}

#[test]
fn a_length_mismatch_leaves_the_command_handle_with_the_caller() {
    let one = geometry_of(1);
    let two = geometry_of(2);
    let per_device = [single(), single()];
    let command = unsafe { tixel_command_each(per_device.as_ptr(), per_device.len()) };
    assert_eq!(
        TIXEL_ERR_INVALID_ARGUMENT,
        encode(one, command).unwrap_err().0
    );
    assert_eq!(1, num_frames_of(two, command));
    unsafe { drop_handle(one) };
    unsafe { drop_handle(two) };
}

#[test]
fn a_rejected_encode_leaves_the_command_handle_with_the_caller() {
    let geometry = geometry_of(1);
    let command = single();
    assert!(encode(std::ptr::null(), command).is_err());
    assert_eq!(
        Err((TIXEL_ERR_INVALID_ARGUMENT, "null command".to_owned())),
        encode(geometry, std::ptr::null_mut())
    );
    assert_eq!(1, num_frames_of(geometry, command));
    unsafe { drop_handle(geometry) };
}

#[test]
fn a_command_that_fails_to_encode_stays_with_the_caller_and_yields_no_frames() {
    let empty = geometry_of(0);
    let one = geometry_of(1);
    let command = single();
    let (code, message) = encode(empty, command).unwrap_err();
    assert_eq!(TIXEL_ERR_INVALID_ARGUMENT, code);
    assert_ne!("", message);
    let frames = tixel_frames_new();
    assert_eq!(TIXEL_OK, unsafe {
        tixel_frames_encode_into(frames, one, command, std::ptr::null_mut(), 0)
    });
    assert_eq!(1, unsafe { tixel_frames_num_frames(frames) });
    unsafe { tixel_frames_free(frames) };
    unsafe { drop_handle(empty) };
    unsafe { drop_handle(one) };
}

#[test]
fn a_handle_given_to_several_devices_is_taken_once() {
    let geometry = geometry_of(3);
    let buffer = modulation_buffer();
    let modulation = unsafe { tixel_op_modulation(0, 10, &raw const buffer, 0, 0) };
    let ops = [modulation, std::ptr::null_mut(), modulation];
    let command = unsafe { tixel_command_each(ops.as_ptr(), ops.len()) };
    let frames = encode(geometry, command).unwrap();
    let shared = unsafe { handle_ref::<Arc<Frames>>(frames) }.unwrap();
    assert!(!shared.is_empty());
    for frame in shared.iter() {
        assert_ne!(Tag::Echo, frame.datagram_for(0).tag);
        assert_eq!(frame.datagram_for(0).tag, frame.datagram_for(2).tag);
        assert_ne!(frame.datagram_for(0).tag, frame.datagram_for(1).tag);
    }
    unsafe { tixel_frames_free(frames) };
    unsafe { drop_handle(geometry) };
}

#[test]
fn a_rejected_sequence_leaves_every_op_handle_with_the_caller() {
    let first = single();
    let second = tixel_op_set_silencer_disable();
    assert!(unsafe { tixel_command_sequence(std::ptr::null(), 2) }.is_null());
    let with_null = [first, std::ptr::null_mut(), second];
    assert!(unsafe { tixel_command_sequence(with_null.as_ptr(), with_null.len()) }.is_null());
    let aliased = [first, second, first];
    assert!(unsafe { tixel_command_sequence(aliased.as_ptr(), aliased.len()) }.is_null());
    let geometry = geometry_of(1);
    let ops = [first, second];
    let command = unsafe { tixel_command_sequence(ops.as_ptr(), ops.len()) };
    assert_eq!(2, num_frames_of(geometry, command));
    unsafe { drop_handle(geometry) };
}

#[test]
fn a_sequence_expands_its_commands_in_order() {
    let geometry = geometry_of(2);
    let per_device = [single(), std::ptr::null_mut()];
    let per_device = unsafe { tixel_command_each(per_device.as_ptr(), per_device.len()) };
    let inner = [single(), single()];
    let inner = unsafe { tixel_command_sequence(inner.as_ptr(), inner.len()) };
    let ops = [single(), per_device, inner];
    let command = unsafe { tixel_command_sequence(ops.as_ptr(), ops.len()) };
    assert_eq!(4, num_frames_of(geometry, command));
    unsafe { drop_handle(geometry) };
}

#[test]
fn an_empty_sequence_encodes_to_no_frames() {
    let geometry = geometry_of(1);
    let command = unsafe { tixel_command_sequence(std::ptr::null(), 0) };
    assert!(!command.is_null());
    assert_eq!(0, num_frames_of(geometry, command));
    unsafe { drop_handle(geometry) };
}

#[test]
fn an_each_that_does_not_match_the_device_count_fails_to_encode() {
    let geometry = geometry_of(2);
    let short = [single()];
    let short = unsafe { tixel_command_each(short.as_ptr(), short.len()) };
    assert!(encode_error(geometry, short).contains("1 entries for 2 devices"));
    let inner = [single(), single(), single()];
    let inner = unsafe { tixel_command_each(inner.as_ptr(), inner.len()) };
    let sequence = [single(), inner];
    let sequence = unsafe { tixel_command_sequence(sequence.as_ptr(), sequence.len()) };
    assert!(encode_error(geometry, sequence).contains("3 entries for 2 devices"));
    unsafe { drop_handle(geometry) };
}

#[test]
fn an_unsent_composed_command_is_freed_with_its_children() {
    let ops = [single(), std::ptr::null_mut()];
    let per_device = unsafe { tixel_command_each(ops.as_ptr(), ops.len()) };
    assert!(!per_device.is_null());
    unsafe { tixel_op_free(per_device) };
}

#[test]
fn frames_are_re_encoded_in_place_even_while_shared() {
    let geometry = geometry_of(1);
    let frames = tixel_frames_new();
    assert_eq!(0, unsafe { tixel_frames_num_frames(frames) });
    assert_eq!(TIXEL_OK, unsafe {
        tixel_frames_encode_into(frames, geometry, single(), std::ptr::null_mut(), 0)
    });
    let held = Arc::clone(unsafe { handle_ref::<Arc<Frames>>(frames) }.unwrap());
    let buffer = modulation_buffer();
    let modulation = unsafe { tixel_op_modulation(0, 10, &raw const buffer, 0, 0) };
    assert_eq!(TIXEL_OK, unsafe {
        tixel_frames_encode_into(frames, geometry, modulation, std::ptr::null_mut(), 0)
    });
    assert!(unsafe { tixel_frames_num_frames(frames) } > 1);
    assert_eq!(1, held.len());
    let command = single();
    assert_eq!(TIXEL_ERR_INVALID_ARGUMENT, unsafe {
        tixel_frames_encode_into(
            std::ptr::null_mut(),
            geometry,
            command,
            std::ptr::null_mut(),
            0,
        )
    });
    unsafe { tixel_op_free(command) };
    unsafe { tixel_frames_free(frames) };
    unsafe { drop_handle(geometry) };
}

#[test]
fn a_buffer_write_longer_than_one_frame_is_split_into_frames() {
    let geometry = geometry_of(1);
    let buffer = ModulationBuffer(vec![0xFF; 4000]);
    let command = unsafe { tixel_op_write_modulation_buffer(0, 0, &raw const buffer) };
    assert!(num_frames_of(geometry, command) > 1);
    unsafe { drop_handle(geometry) };
}

#[test]
fn a_pulse_width_is_validated_with_the_rust_message() {
    let mut err = [0 as c_char; 128];
    assert_eq!(TIXEL_OK, unsafe {
        tixel_pulse_width_new(128, err.as_mut_ptr(), err.len())
    });
    assert_eq!(TIXEL_ERR_INVALID_ARGUMENT, unsafe {
        tixel_pulse_width_new(129, err.as_mut_ptr(), err.len())
    });
    let message = unsafe { std::ffi::CStr::from_ptr(err.as_ptr()) }.to_string_lossy();
    assert_eq!(PulseWidth::new(129).unwrap_err().to_string(), message);
    let mut out = 0u8;
    assert_eq!(TIXEL_OK, unsafe {
        tixel_pulse_width_from_duty(0.25, &raw mut out, err.as_mut_ptr(), err.len())
    });
    assert_eq!(64, out);
    let table = [129u8; PWE_TABLE_SIZE];
    assert!(unsafe { tixel_op_set_pulse_width_table(table.as_ptr()) }.is_null());
}

#[test]
fn the_defaults_match_rust() {
    let (mut intensity, mut phase, mut strict) = (0u64, 0u64, false);
    assert_eq!(TIXEL_OK, unsafe {
        tixel_silencer_default_completion_time(&raw mut intensity, &raw mut phase, &raw mut strict)
    });
    let default = FixedCompletionTime::default();
    assert_eq!(
        (
            to_ns(default.intensity),
            to_ns(default.phase),
            default.strict_mode
        ),
        (intensity, phase, strict)
    );
    assert_eq!(
        FociStmOption::default().sound_speed.m_s(),
        tixel_foci_stm_option_default_sound_speed()
    );
    let mut config = TixelFirmwareConfig::from(FirmwareConfig::default());
    config.ptp_kp_milli += 1;
    assert_eq!(TIXEL_OK, unsafe {
        tixel_firmware_config_default(&raw mut config)
    });
    assert_eq!(FirmwareConfig::default(), FirmwareConfig::from(config));
}

#[test]
fn every_firmware_config_field_survives_the_round_trip() {
    let config = FirmwareConfig {
        ptp_sync_interval: Duration::from_millis(10),
        ptp_step_threshold: Duration::from_nanos(123),
        ptp_max_rate_ppb: 1,
        ptp_kp_milli: 2,
        ptp_ki_milli: 3,
        failsafe_host_timeout: Some(Duration::from_millis(4)),
        failsafe_ptp_unlock_timeout: None,
        watchdog_timeout: Some(Duration::ZERO),
    };
    assert_eq!(
        config,
        FirmwareConfig::from(TixelFirmwareConfig::from(config))
    );
}

#[test]
fn a_null_completion_callback_is_ignored() {
    unsafe {
        tixel_client_send_request(
            std::ptr::null(),
            -1,
            request(0),
            std::ptr::null(),
            None,
            std::ptr::null_mut(),
        );
    };
}

#[test]
fn a_null_client_completes_with_an_error() {
    let (code, value, message) = wait(|cb, user_data| unsafe {
        tixel_client_send_request(
            std::ptr::null(),
            -1,
            request(0),
            std::ptr::null(),
            cb,
            user_data,
        );
    });
    assert_eq!(
        (TIXEL_ERR_INVALID_ARGUMENT, 0, "null client"),
        (code, value, message.as_str())
    );
}

fn open(geometry: *const Geometry, iface_kind: u8) -> Completion {
    wait(|cb, user_data| unsafe {
        tixel_client_open(
            geometry,
            iface_kind,
            std::ptr::null(),
            udp::TixelTransportOption::from(&TransportOption::default()),
            std::ptr::null(),
            cb,
            user_data,
        );
    })
}

#[test]
fn a_rejected_client_open_reports_the_reason() {
    let (code, client, message) = open(std::ptr::null(), udp::TIXEL_IFACE_AUTO);
    assert_eq!(TIXEL_ERR_INVALID_ARGUMENT, code);
    assert_eq!(0, client);
    assert_eq!("null argument", message);

    let geometry = Geometry::new(vec![Tixel::default()]);
    let (code, client, message) = open(&raw const geometry, udp::TIXEL_IFACE_NAME);
    assert_eq!(TIXEL_ERR_INVALID_ARGUMENT, code);
    assert_eq!(0, client);
    assert_eq!("null iface", message);
}

#[test]
fn a_client_open_without_a_callback_does_nothing() {
    let geometry = Geometry::new(vec![Tixel::default()]);
    unsafe {
        tixel_client_open(
            &raw const geometry,
            udp::TIXEL_IFACE_AUTO,
            std::ptr::null(),
            udp::TixelTransportOption::from(&TransportOption::default()),
            std::ptr::null(),
            None,
            std::ptr::null_mut(),
        );
    }
}

#[test]
fn a_client_drives_the_udp_emulator() {
    let host = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let emulator = host.block_on(UdpEmulator::bind(2, 0)).unwrap();
    let port = emulator.port().unwrap();
    let serving = std::thread::spawn(move || {
        let _ = host.block_on(emulator.run());
    });

    let geometry = geometry_of(2);
    let option = udp::TixelTransportOption::from(&TransportOption {
        iface: Interface::Loopback(port),
        ..TransportOption::default()
    });
    let port = std::ffi::CString::new(port.to_string()).unwrap();
    let (code, client, message) = wait(|cb, user_data| unsafe {
        tixel_client_open(
            geometry,
            udp::TIXEL_IFACE_LOOPBACK,
            port.as_ptr(),
            option,
            std::ptr::null(),
            cb,
            user_data,
        );
    });
    assert_eq!(TIXEL_OK, code, "{message}");
    let client = client as *mut ClientHandle;
    assert_eq!(2, unsafe { tixel_client_num_devices(client) });

    let phases = tixel_ffi_abi::Buffer(vec![vec![Phase(0x40); Tixel::NUM_TRANSDUCERS]; 2]);
    let amps = tixel_ffi_abi::Buffer(vec![vec![Intensity::MAX; Tixel::NUM_TRANSDUCERS]; 2]);
    let modulation = modulation_buffer();
    let point = TixelStmControlPoint {
        point: [0.0, 0.0, 150.0],
        phase_offset: 0,
    };
    let points = [point, point];
    let intensities = [0xFF, 0x80];
    let phase_ptrs = [&raw const phases, &raw const phases];
    let amp_ptrs = [&raw const amps, &raw const amps];
    let ops = [
        tixel_op_set_silencer_disable(),
        unsafe { tixel_op_pattern(0, &raw const phases, &raw const amps, 0, 0) },
        unsafe { tixel_op_modulation(0, 10, &raw const modulation, 0, 0) },
        unsafe {
            tixel_op_foci_stm(
                10,
                points.as_ptr(),
                2,
                1,
                intensities.as_ptr(),
                1,
                340.0,
                0,
                0,
            )
        },
        unsafe {
            tixel_op_pattern_stm(10, phase_ptrs.as_ptr(), 2, amp_ptrs.as_ptr(), 2, 0, 0, 0, 1)
        },
    ];
    let command = unsafe { tixel_command_sequence(ops.as_ptr(), ops.len()) };
    let frames = encode(geometry, command).unwrap();
    let (code, _, message) = wait(|cb, user_data| unsafe {
        tixel_client_send(client, -1, frames, std::ptr::null(), cb, user_data);
    });
    assert_eq!(TIXEL_OK, code, "{message}");

    for (code, _, message) in submit(client, frames) {
        assert_eq!(TIXEL_OK, code, "{message}");
    }

    check_reads(client);

    unsafe { tixel_frames_free(frames) };
    unsafe { tixel_client_free(client) };
    unsafe { drop_handle(geometry) };
    drop(serving);
}
