use std::time::Duration;

use super::Controller;
use crate::error::Error;
use crate::instruction::{self, SyncState};

const LOCK_POLL_INTERVAL: Duration = Duration::from_millis(100);

impl Controller {
    pub(super) async fn wait_clocks_converged(&self) -> Result<(), Error> {
        let mut logged = false;
        while let Some(unit) = self
            .send(instruction::ReadSyncStatus)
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
            tokio::time::sleep(LOCK_POLL_INTERVAL).await;
        }
        Ok(())
    }
}
