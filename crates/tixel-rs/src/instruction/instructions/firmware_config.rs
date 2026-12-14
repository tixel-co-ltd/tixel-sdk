use core::{num::NonZeroU32, time::Duration};

use bytes::BytesMut;
use tixel_protocol::GatewayConfigPayload;
use zerocopy::{FromBytes, IntoBytes};

use crate::{
    instruction::HalError,
    instruction::RxFrame,
    instruction::{Instruction, Response, Tag, check_response_error},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FirmwareConfig {
    pub ptp_sync_interval: Duration,
    pub ptp_step_threshold: Duration,
    pub ptp_max_rate_ppb: u32,
    pub ptp_kp_milli: u32,
    pub ptp_ki_milli: u32,
    pub failsafe_host_timeout: Option<Duration>,
    pub failsafe_ptp_unlock_timeout: Option<Duration>,
    pub watchdog_timeout: Option<Duration>,
}

fn saturating_u32(value: u128) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

impl FirmwareConfig {
    fn to_payload(self) -> GatewayConfigPayload {
        GatewayConfigPayload {
            ptp_sync_interval_ms: saturating_u32(self.ptp_sync_interval.as_millis()).into(),
            ptp_step_threshold_ns: saturating_u32(self.ptp_step_threshold.as_nanos()).into(),
            ptp_max_rate_ppb: self.ptp_max_rate_ppb.into(),
            ptp_kp_milli: self.ptp_kp_milli.into(),
            ptp_ki_milli: self.ptp_ki_milli.into(),
            failsafe_host_timeout_ms: self
                .failsafe_host_timeout
                .map_or(0, |d| saturating_u32(d.as_millis()).max(1))
                .into(),
            failsafe_ptp_unlock_timeout_ms: self
                .failsafe_ptp_unlock_timeout
                .map_or(0, |d| saturating_u32(d.as_millis()).max(1))
                .into(),
            watchdog_timeout_ms: self
                .watchdog_timeout
                .map_or(0, |d| saturating_u32(d.as_millis()).max(1))
                .into(),
            ..GatewayConfigPayload::DEFAULT
        }
    }

    fn from_payload(payload: &GatewayConfigPayload) -> Self {
        Self {
            ptp_sync_interval: Duration::from_millis(u64::from(payload.ptp_sync_interval_ms.get())),
            ptp_step_threshold: Duration::from_nanos(u64::from(
                payload.ptp_step_threshold_ns.get(),
            )),
            ptp_max_rate_ppb: payload.ptp_max_rate_ppb.get(),
            ptp_kp_milli: payload.ptp_kp_milli.get(),
            ptp_ki_milli: payload.ptp_ki_milli.get(),
            failsafe_host_timeout: NonZeroU32::new(payload.failsafe_host_timeout_ms.get())
                .map(|ms| Duration::from_millis(u64::from(ms.get()))),
            failsafe_ptp_unlock_timeout: NonZeroU32::new(
                payload.failsafe_ptp_unlock_timeout_ms.get(),
            )
            .map(|ms| Duration::from_millis(u64::from(ms.get()))),
            watchdog_timeout: NonZeroU32::new(payload.watchdog_timeout_ms.get())
                .map(|ms| Duration::from_millis(u64::from(ms.get()))),
        }
    }
}

impl Default for FirmwareConfig {
    fn default() -> Self {
        Self::from_payload(&GatewayConfigPayload::DEFAULT)
    }
}

pub struct GatewaySetConfig(pub FirmwareConfig);

pub struct GatewaySetConfigResponse;

impl Instruction for GatewaySetConfig {
    type Response = GatewaySetConfigResponse;

    fn tag() -> Tag {
        Tag::GatewaySetConfig
    }

    fn serialize(&self, buf: &mut BytesMut) {
        buf.extend_from_slice(self.0.to_payload().as_bytes());
    }

    fn create_response(&self) -> Self::Response {
        GatewaySetConfigResponse
    }
}

impl Response for GatewaySetConfigResponse {
    type Output = ();

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        check_response_error(&frame)
    }
}

pub struct GatewayReadConfig;

pub struct GatewayReadConfigResponse;

impl Instruction for GatewayReadConfig {
    type Response = GatewayReadConfigResponse;

    fn tag() -> Tag {
        Tag::GatewayReadConfig
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        GatewayReadConfigResponse
    }
}

impl Response for GatewayReadConfigResponse {
    type Output = FirmwareConfig;

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        check_response_error(&frame)?;
        let (payload, _) = GatewayConfigPayload::ref_from_prefix(&frame.payload)
            .map_err(|_| HalError::InvalidResponse)?;
        Ok(FirmwareConfig::from_payload(payload))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_matches_the_gateway_defaults() {
        let config = FirmwareConfig::default();
        assert_eq!(config.ptp_sync_interval, Duration::from_millis(125));
        assert_eq!(config.ptp_step_threshold, Duration::from_millis(1));
        assert_eq!(config.ptp_max_rate_ppb, 5_000_000);
        assert_eq!((config.ptp_kp_milli, config.ptp_ki_milli), (1_400, 80));
        assert_eq!(config.failsafe_host_timeout, None);
        assert_eq!(config.failsafe_ptp_unlock_timeout, None);
        assert_eq!(config.watchdog_timeout, None);
        assert_eq!(config.to_payload(), GatewayConfigPayload::DEFAULT);
    }

    #[test]
    fn a_config_round_trips_through_the_wire() {
        let config = FirmwareConfig {
            ptp_sync_interval: Duration::from_millis(250),
            ptp_step_threshold: Duration::from_micros(200),
            failsafe_host_timeout: Some(Duration::from_millis(1_500)),
            ..FirmwareConfig::default()
        };
        let payload = config.to_payload();
        assert_eq!(payload.validate(), Ok(()));
        assert_eq!(FirmwareConfig::from_payload(&payload), config);
    }

    #[test]
    fn a_zero_timeout_is_sent_as_an_invalid_value_rather_than_as_disabled() {
        let config = FirmwareConfig {
            failsafe_host_timeout: Some(Duration::ZERO),
            ..FirmwareConfig::default()
        };
        assert_eq!(config.to_payload().failsafe_host_timeout_ms.get(), 1);
        assert!(config.to_payload().validate().is_err());
    }
}
