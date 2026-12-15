use alloc::{vec, vec::Vec};
use core::time::Duration;

use super::{Controller, NO_DEADLINE};
use crate::error::Error;
use crate::instruction::{self, SyncState, SyncStatus};
use crate::transport::Transport;
use crate::udp::Channel;

const ENABLE_POLL_INTERVAL: Duration = Duration::from_millis(100);
const LOCK_POLL_INTERVAL: Duration = Duration::from_millis(100);
const ENABLE_LAND_TIMEOUT: Duration = Duration::from_millis(2_000);
const ENABLE_EDGE_SPREAD_LIMIT: Duration = Duration::from_millis(500);
const ENABLE_AT_BUSY_BACKOFF: Duration = Duration::from_millis(20);
const ENABLE_AT_ATTEMPTS: usize = 3;

#[derive(Debug, thiserror::Error)]
enum Misalignment {
    #[error("device {device} did not start its output within the enable window")]
    EnableMissed { device: usize },
    #[error("device {device} started its output {periods} carrier period(s) late")]
    Late { device: usize, periods: u8 },
    #[error("devices started their output on different PPS edges ({spread_ms} ms apart)")]
    EdgeSpread { spread_ms: u128 },
}

impl<T: Transport> Controller<T> {
    pub async fn set_sync_enabled(&self, enabled: bool) -> Result<(), Error> {
        self.request(instruction::EnableSync { enabled }, NO_DEADLINE)
            .await
            .map(|_| ())
    }

    pub async fn read_sync_status(&self) -> Result<Vec<SyncStatus>, Error> {
        self.request(instruction::ReadSyncStatus, NO_DEADLINE).await
    }

    pub async fn set_sync_enabled_at(&self, seconds: u64) -> Result<(), Error> {
        for attempt in 1..=ENABLE_AT_ATTEMPTS {
            let result = self
                .request(instruction::EnableSyncAt { seconds }, NO_DEADLINE)
                .await;
            match result {
                Err(Error::DeviceError {
                    kind: crate::ErrorKind::Busy,
                    ..
                }) if attempt < ENABLE_AT_ATTEMPTS => {
                    self.transport.sleep(ENABLE_AT_BUSY_BACKOFF).await;
                }
                other => return other.map(|_| ()),
            }
        }
        unreachable!("the last attempt returns")
    }

    pub(super) async fn wait_clocks_converged(&self) -> Result<(), Error> {
        let mut logged = false;
        while let Some(unit) = self
            .read_sync_status()
            .await?
            .iter()
            .position(|s| s.state != SyncState::Locked)
        {
            if !logged {
                tracing::info!(
                    device = unit,
                    "waiting for the devices to lock their clocks"
                );
                logged = true;
            }
            self.transport.sleep(LOCK_POLL_INTERVAL).await;
        }
        Ok(())
    }

    pub(super) async fn synchronize(&self) -> Result<(), Error> {
        loop {
            self.wait_clocks_converged().await?;
            match self.realign_once().await? {
                None => return Ok(()),
                Some(failure) => tracing::warn!("retrying synchronize: {failure}"),
            }
        }
    }

    async fn realign_once(&self) -> Result<Option<Misalignment>, Error> {
        self.set_sync_enabled(false).await?;
        self.request(instruction::ArrayRealign, NO_DEADLINE).await?;
        let before = self.read_sync_status().await?;
        self.set_sync_enabled(true).await?;
        let (landed, status) = self.await_sync_enable(&before).await?;
        if let Some(unit) = landed.iter().position(Option::is_none) {
            return Ok(Some(Misalignment::EnableMissed { device: unit }));
        }
        if let Some((unit, periods)) = status.iter().enumerate().find_map(|(unit, s)| {
            (s.enable_late_periods != 0).then_some((unit, s.enable_late_periods))
        }) {
            return Ok(Some(Misalignment::Late {
                device: unit,
                periods,
            }));
        }
        let spread_ns = match (landed.iter().flatten().min(), landed.iter().flatten().max()) {
            (Some(first), Some(last)) => last - first,
            _ => 0,
        };
        if spread_ns > ENABLE_EDGE_SPREAD_LIMIT.as_nanos() as i128 {
            return Ok(Some(Misalignment::EdgeSpread {
                spread_ms: (spread_ns / 1_000_000) as u128,
            }));
        }
        Ok(None)
    }

    async fn await_sync_enable(
        &self,
        before: &[SyncStatus],
    ) -> Result<(Vec<Option<i128>>, Vec<SyncStatus>), Error> {
        let transport = &self.transport;
        let started = transport.now();
        let deadline = T::after(started, ENABLE_LAND_TIMEOUT);
        let mut landed = vec![None; before.len()];
        loop {
            transport.sleep(ENABLE_POLL_INTERVAL).await;
            let polled_at = T::signed_nanos_between(started, transport.now());
            let status = self.read_sync_status().await?;
            for (unit, s) in status.iter().enumerate() {
                if landed[unit].is_none() && s.enable_seq != before[unit].enable_seq {
                    landed[unit] = Some(polled_at);
                }
            }
            if landed.iter().all(Option::is_some)
                || T::signed_nanos_between(deadline, self.transport.now()) >= 0
            {
                return Ok((landed, status));
            }
        }
    }
}
