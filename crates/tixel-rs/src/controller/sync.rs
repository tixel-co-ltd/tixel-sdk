use alloc::vec::Vec;
use core::time::Duration;

use super::Controller;
use crate::error::Error;
use crate::instruction::{self, SyncState, SyncStatus};
use crate::transport::Transport;
use crate::udp::Channel;

const LOCK_POLL_INTERVAL: Duration = Duration::from_millis(100);
const ENABLE_AT_BUSY_BACKOFF: Duration = Duration::from_millis(20);
const ENABLE_AT_ATTEMPTS: usize = 3;

impl<T: Transport> Controller<T> {
    async fn read_sync_status(&self) -> Result<Vec<SyncStatus>, Error> {
        self.request(instruction::ReadSyncStatus).await
    }

    pub async fn set_sync_enabled_at(&self, seconds: u64) -> Result<(), Error> {
        for attempt in 1..=ENABLE_AT_ATTEMPTS {
            let result = self.request(instruction::EnableSyncAt { seconds }).await;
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
}
