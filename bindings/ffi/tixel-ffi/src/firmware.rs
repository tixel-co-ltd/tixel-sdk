use std::time::Duration;

use tixel_ffi_abi::{to_ns, write_out};
use tixel_rs::{FirmwareConfig, FirmwareVersion};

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

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct TixelFirmwareVersion {
    pub major: u8,
    pub minor: u8,
    pub patch: u16,
}

impl From<FirmwareVersion> for TixelFirmwareVersion {
    fn from(version: FirmwareVersion) -> Self {
        Self {
            major: version.major,
            minor: version.minor,
            patch: version.patch,
        }
    }
}
