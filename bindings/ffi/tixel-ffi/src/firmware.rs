use std::time::Duration;

use tixel_ffi_abi::{TIXEL_ERR_INVALID_ARGUMENT, drop_handle, handle_ref, to_ns, write_out};
use tixel_rs::FirmwareConfig;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TixelFirmwareConfig {
    pub ptp_sync_interval_ns: u64,
    pub ptp_step_threshold_ns: u64,
    pub ptp_max_rate_ppb: u32,
    pub ptp_kp_milli: u32,
    pub ptp_ki_milli: u32,
    pub has_failsafe_host_timeout: bool,
    pub failsafe_host_timeout_ns: u64,
    pub has_failsafe_ptp_unlock_timeout: bool,
    pub failsafe_ptp_unlock_timeout_ns: u64,
    pub has_watchdog_timeout: bool,
    pub watchdog_timeout_ns: u64,
}

impl From<FirmwareConfig> for TixelFirmwareConfig {
    fn from(config: FirmwareConfig) -> Self {
        Self {
            ptp_sync_interval_ns: to_ns(config.ptp_sync_interval),
            ptp_step_threshold_ns: to_ns(config.ptp_step_threshold),
            ptp_max_rate_ppb: config.ptp_max_rate_ppb,
            ptp_kp_milli: config.ptp_kp_milli,
            ptp_ki_milli: config.ptp_ki_milli,
            has_failsafe_host_timeout: config.failsafe_host_timeout.is_some(),
            failsafe_host_timeout_ns: config.failsafe_host_timeout.map_or(0, to_ns),
            has_failsafe_ptp_unlock_timeout: config.failsafe_ptp_unlock_timeout.is_some(),
            failsafe_ptp_unlock_timeout_ns: config.failsafe_ptp_unlock_timeout.map_or(0, to_ns),
            has_watchdog_timeout: config.watchdog_timeout.is_some(),
            watchdog_timeout_ns: config.watchdog_timeout.map_or(0, to_ns),
        }
    }
}

impl From<TixelFirmwareConfig> for FirmwareConfig {
    fn from(config: TixelFirmwareConfig) -> Self {
        let optional = |has: bool, ns: u64| has.then(|| Duration::from_nanos(ns));
        Self {
            ptp_sync_interval: Duration::from_nanos(config.ptp_sync_interval_ns),
            ptp_step_threshold: Duration::from_nanos(config.ptp_step_threshold_ns),
            ptp_max_rate_ppb: config.ptp_max_rate_ppb,
            ptp_kp_milli: config.ptp_kp_milli,
            ptp_ki_milli: config.ptp_ki_milli,
            failsafe_host_timeout: optional(
                config.has_failsafe_host_timeout,
                config.failsafe_host_timeout_ns,
            ),
            failsafe_ptp_unlock_timeout: optional(
                config.has_failsafe_ptp_unlock_timeout,
                config.failsafe_ptp_unlock_timeout_ns,
            ),
            watchdog_timeout: optional(config.has_watchdog_timeout, config.watchdog_timeout_ns),
        }
    }
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_firmware_config_default(
    out: *mut TixelFirmwareConfig,
) -> i32 {
    unsafe { write_out(out, FirmwareConfig::default().into()) }
}

pub(crate) struct FirmwareConfigArray(pub(crate) Vec<TixelFirmwareConfig>);

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_firmware_config_array_len(
    array: *const FirmwareConfigArray,
) -> usize {
    unsafe { handle_ref(array) }.map_or(0, |a| a.0.len())
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_firmware_config_array_get(
    array: *const FirmwareConfigArray,
    index: usize,
    out: *mut TixelFirmwareConfig,
) -> i32 {
    let Some(config) = (unsafe { handle_ref(array) }).and_then(|a| a.0.get(index)) else {
        return TIXEL_ERR_INVALID_ARGUMENT;
    };
    unsafe { write_out(out, *config) }
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_firmware_config_array_free(array: *mut FirmwareConfigArray) {
    unsafe { drop_handle(array) }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct TixelFirmwareVersion {
    pub major: u8,
    pub minor: u8,
    pub patch: u16,
}

pub(crate) struct FirmwareVersionArray(pub(crate) Vec<Vec<TixelFirmwareVersion>>);

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_firmware_version_array_num_units(
    array: *const FirmwareVersionArray,
) -> usize {
    unsafe { handle_ref(array) }.map_or(0, |a| a.0.len())
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_firmware_version_array_len(
    array: *const FirmwareVersionArray,
    unit: usize,
) -> usize {
    unsafe { handle_ref(array) }
        .and_then(|a| a.0.get(unit))
        .map_or(0, Vec::len)
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_firmware_version_array_get(
    array: *const FirmwareVersionArray,
    unit: usize,
    index: usize,
    out: *mut TixelFirmwareVersion,
) -> i32 {
    let Some(version) = (unsafe { handle_ref(array) })
        .and_then(|a| a.0.get(unit))
        .and_then(|unit| unit.get(index))
    else {
        return TIXEL_ERR_INVALID_ARGUMENT;
    };
    unsafe { write_out(out, *version) }
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_firmware_version_array_free(
    array: *mut FirmwareVersionArray,
) {
    unsafe { drop_handle(array) }
}
