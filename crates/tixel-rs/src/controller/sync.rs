use core::time::Duration;

use super::Controller;
use crate::error::Error;
use crate::instruction::{self, SyncState};
use crate::transport::Transport;
use crate::udp::Channel;

const LOCK_POLL_INTERVAL: Duration = Duration::from_millis(100);

impl<T: Transport> Controller<T> {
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
            self.transport.sleep(LOCK_POLL_INTERVAL).await;
        }
        Ok(())
    }
}
