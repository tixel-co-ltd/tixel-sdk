use core::ops::RangeInclusive;

use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned, little_endian::U32};

use crate::ErrorKind;

const PTP_SYNC_INTERVAL_MS: RangeInclusive<u32> = 125..=1_000;
const PTP_STEP_THRESHOLD_NS: RangeInclusive<u32> = 100_000..=10_000_000;
const PTP_MAX_RATE_PPB: RangeInclusive<u32> = 100_000..=5_000_000;
const PTP_KP_MILLI: RangeInclusive<u32> = 100..=1_500;
const PTP_KI_MILLI: RangeInclusive<u32> = 0..=1_000;
const FAILSAFE_HOST_TIMEOUT_MS: RangeInclusive<u32> = 100..=60_000;
const FAILSAFE_PTP_UNLOCK_TIMEOUT_MS: RangeInclusive<u32> = 3_000..=60_000;
pub const WATCHDOG_TIMEOUT_MS: RangeInclusive<u32> = 6_000..=8_000;
const RESERVED_LEN: usize = 16;

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[cfg_attr(any(feature = "impl-debug", test), derive(Debug))]
pub struct GatewayConfigPayload {
    pub ptp_sync_interval_ms: U32,
    pub ptp_step_threshold_ns: U32,
    pub ptp_max_rate_ppb: U32,
    pub ptp_kp_milli: U32,
    pub ptp_ki_milli: U32,
    pub failsafe_host_timeout_ms: U32,
    pub failsafe_ptp_unlock_timeout_ms: U32,
    pub watchdog_timeout_ms: U32,
    pub reserved: [u8; RESERVED_LEN],
}

const _: () = assert!(size_of::<GatewayConfigPayload>() == 48);

impl GatewayConfigPayload {
    pub const DEFAULT: Self = Self {
        ptp_sync_interval_ms: U32::new(125),
        ptp_step_threshold_ns: U32::new(1_000_000),
        ptp_max_rate_ppb: U32::new(5_000_000),
        ptp_kp_milli: U32::new(1_400),
        ptp_ki_milli: U32::new(80),
        failsafe_host_timeout_ms: U32::new(0),
        failsafe_ptp_unlock_timeout_ms: U32::new(0),
        watchdog_timeout_ms: U32::new(0),
        reserved: [0; RESERVED_LEN],
    };

    pub fn validate(&self) -> Result<(), ErrorKind> {
        let timeout_ok =
            |ms: U32, range: RangeInclusive<u32>| ms.get() == 0 || range.contains(&ms.get());
        let valid = PTP_SYNC_INTERVAL_MS.contains(&self.ptp_sync_interval_ms.get())
            && PTP_STEP_THRESHOLD_NS.contains(&self.ptp_step_threshold_ns.get())
            && PTP_MAX_RATE_PPB.contains(&self.ptp_max_rate_ppb.get())
            && PTP_KP_MILLI.contains(&self.ptp_kp_milli.get())
            && PTP_KI_MILLI.contains(&self.ptp_ki_milli.get())
            && timeout_ok(self.failsafe_host_timeout_ms, FAILSAFE_HOST_TIMEOUT_MS)
            && timeout_ok(
                self.failsafe_ptp_unlock_timeout_ms,
                FAILSAFE_PTP_UNLOCK_TIMEOUT_MS,
            )
            && timeout_ok(self.watchdog_timeout_ms, WATCHDOG_TIMEOUT_MS)
            && self.reserved == [0; RESERVED_LEN];
        if valid {
            Ok(())
        } else {
            Err(ErrorKind::InvalidConfig)
        }
    }
}

impl Default for GatewayConfigPayload {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(edit: impl FnOnce(&mut GatewayConfigPayload)) -> Result<(), ErrorKind> {
        let mut payload = GatewayConfigPayload::DEFAULT;
        edit(&mut payload);
        payload.validate()
    }

    #[test]
    fn the_default_is_valid() {
        assert_eq!(GatewayConfigPayload::DEFAULT.validate(), Ok(()));
    }

    #[test]
    fn every_range_accepts_its_bounds_and_rejects_one_past_them() {
        type Field = fn(&mut GatewayConfigPayload) -> &mut U32;
        let fields: [(Field, RangeInclusive<u32>); 5] = [
            (|p| &mut p.ptp_sync_interval_ms, PTP_SYNC_INTERVAL_MS),
            (|p| &mut p.ptp_step_threshold_ns, PTP_STEP_THRESHOLD_NS),
            (|p| &mut p.ptp_max_rate_ppb, PTP_MAX_RATE_PPB),
            (|p| &mut p.ptp_kp_milli, PTP_KP_MILLI),
            (|p| &mut p.ptp_ki_milli, PTP_KI_MILLI),
        ];
        for (field, range) in fields {
            let set = |v: u32| with(|p| *field(p) = v.into());
            assert_eq!(set(*range.start()), Ok(()));
            assert_eq!(set(*range.end()), Ok(()));
            assert_eq!(set(*range.end() + 1), Err(ErrorKind::InvalidConfig));
            if *range.start() > 0 {
                assert_eq!(set(*range.start() - 1), Err(ErrorKind::InvalidConfig));
            }
        }
    }

    #[test]
    fn failsafe_timeouts_are_zero_or_within_range() {
        type Field = fn(&mut GatewayConfigPayload) -> &mut U32;
        let fields: [(Field, u32); 2] = [
            (|p| &mut p.failsafe_host_timeout_ms, 100),
            (|p| &mut p.failsafe_ptp_unlock_timeout_ms, 3_000),
        ];
        for (field, min) in fields {
            let set = |v: u32| with(|p| *field(p) = v.into());
            assert_eq!(set(0), Ok(()));
            assert_eq!(set(min - 1), Err(ErrorKind::InvalidConfig));
            assert_eq!(set(min), Ok(()));
            assert_eq!(set(60_000), Ok(()));
            assert_eq!(set(60_001), Err(ErrorKind::InvalidConfig));
        }
    }

    #[test]
    fn the_watchdog_timeout_is_zero_or_within_range() {
        let set = |v: u32| with(|p| p.watchdog_timeout_ms = v.into());
        assert_eq!(set(0), Ok(()));
        assert_eq!(set(5_999), Err(ErrorKind::InvalidConfig));
        assert_eq!(set(6_000), Ok(()));
        assert_eq!(set(8_000), Ok(()));
        assert_eq!(set(8_001), Err(ErrorKind::InvalidConfig));
    }

    #[test]
    fn a_nonzero_reserved_byte_is_refused() {
        assert_eq!(
            with(|p| p.reserved[RESERVED_LEN - 1] = 1),
            Err(ErrorKind::InvalidConfig)
        );
    }
}
