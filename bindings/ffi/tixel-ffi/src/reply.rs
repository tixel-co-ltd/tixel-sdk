use std::ffi::c_char;

use tixel_binding_rt::Reply;
use tixel_ffi_abi::{
    TIXEL_ERR_INVALID_ARGUMENT, TIXEL_OK, drop_handle, handle_ref, write_cstr, write_out,
};
use tixel_rs::instruction::SyncState;

use crate::error_code;
use crate::firmware::{TixelFirmwareConfig, TixelFirmwareVersion};

const SERIAL_NUMBER_LEN: usize = 12;

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct TixelDeviceInfo {
    pub serial_number: [u8; SERIAL_NUMBER_LEN],
    pub has_bootloader_version: bool,
    pub bootloader_version: TixelFirmwareVersion,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct TixelSyncStatus {
    pub state: u8,
    pub stopped_by_sync_loss: bool,
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_reply_len(reply: *const Reply) -> usize {
    match unsafe { handle_ref(reply) } {
        Some(Reply::FirmwareVersion(v)) => v.len(),
        Some(Reply::DeviceInfo(v)) => v.len(),
        Some(Reply::Heartbeat(v)) => v.len(),
        Some(Reply::SyncStatus(v)) => v.len(),
        Some(Reply::Config(v)) => v.len(),
        Some(Reply::Done) | None => 0,
    }
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_reply_firmware_version(
    reply: *const Reply,
    index: usize,
    out: *mut TixelFirmwareVersion,
) -> i32 {
    let Some(Reply::FirmwareVersion(versions)) = (unsafe { handle_ref(reply) }) else {
        return TIXEL_ERR_INVALID_ARGUMENT;
    };
    versions
        .get(index)
        .map_or(TIXEL_ERR_INVALID_ARGUMENT, |&version| unsafe {
            write_out(out, version.into())
        })
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_reply_device_info(
    reply: *const Reply,
    index: usize,
    out: *mut TixelDeviceInfo,
) -> i32 {
    let Some(Reply::DeviceInfo(infos)) = (unsafe { handle_ref(reply) }) else {
        return TIXEL_ERR_INVALID_ARGUMENT;
    };
    infos
        .get(index)
        .map_or(TIXEL_ERR_INVALID_ARGUMENT, |info| unsafe {
            write_out(
                out,
                TixelDeviceInfo {
                    serial_number: info.serial_number.0,
                    has_bootloader_version: info.bootloader_version.is_some(),
                    bootloader_version: info
                        .bootloader_version
                        .unwrap_or(tixel_rs::FirmwareVersion::new(0, 0, 0))
                        .into(),
                },
            )
        })
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_reply_heartbeat(
    reply: *const Reply,
    index: usize,
    out_code: *mut i32,
    out_err: *mut c_char,
    out_err_len: usize,
) -> i32 {
    let Some(Reply::Heartbeat(health)) = (unsafe { handle_ref(reply) }) else {
        return TIXEL_ERR_INVALID_ARGUMENT;
    };
    let Some(health) = health.get(index) else {
        return TIXEL_ERR_INVALID_ARGUMENT;
    };
    match health {
        Ok(()) => unsafe { write_out(out_code, TIXEL_OK) },
        Err(e) => {
            unsafe { write_cstr(out_err, out_err_len, &e.to_string()) };
            unsafe { write_out(out_code, error_code(e)) }
        }
    }
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_reply_sync_status(
    reply: *const Reply,
    index: usize,
    out: *mut TixelSyncStatus,
) -> i32 {
    let Some(Reply::SyncStatus(statuses)) = (unsafe { handle_ref(reply) }) else {
        return TIXEL_ERR_INVALID_ARGUMENT;
    };
    statuses
        .get(index)
        .map_or(TIXEL_ERR_INVALID_ARGUMENT, |status| unsafe {
            write_out(
                out,
                TixelSyncStatus {
                    state: SyncState::to_wire(status.state),
                    stopped_by_sync_loss: status.stopped_by_sync_loss,
                },
            )
        })
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_reply_config(
    reply: *const Reply,
    index: usize,
    out: *mut TixelFirmwareConfig,
) -> i32 {
    let Some(Reply::Config(configs)) = (unsafe { handle_ref(reply) }) else {
        return TIXEL_ERR_INVALID_ARGUMENT;
    };
    configs
        .get(index)
        .map_or(TIXEL_ERR_INVALID_ARGUMENT, |&config| unsafe {
            write_out(out, config.into())
        })
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_reply_free(reply: *mut Reply) {
    unsafe { drop_handle(reply) }
}
