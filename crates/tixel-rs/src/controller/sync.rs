use std::time::Duration;

use tixel_firmware_protocol::{
    array::instruction::{ReadSyncDiag, Realign},
    gateway::{
        SyncState,
        instruction::{EnableSync, ReadSyncStatus},
    },
    params::ULTRASOUND_FREQ_HZ,
};

use super::Controller;
use crate::error::Error;

const LOCK_POLL_INTERVAL: Duration = Duration::from_millis(100);
const START_POLL_INTERVAL: Duration = Duration::from_millis(50);
const MAX_EDGE_SPREAD: u32 = ULTRASOUND_FREQ_HZ / 2;

impl Controller {
    pub(super) async fn wait_clocks_converged(&self) -> Result<(), Error> {
        tracing::info!("waiting for the devices to lock their clocks");
        while self
            .send(ReadSyncStatus)
            .await?
            .iter()
            .any(|s| s.state() != SyncState::Locked)
        {
            tokio::time::sleep(LOCK_POLL_INTERVAL).await;
        }
        tracing::info!("devices have locked their clocks");
        Ok(())
    }

    pub(crate) async fn synchronize(&self) -> Result<(), Error> {
        loop {
            match self.start_together().await {
                Err(e @ Error::Misaligned { .. }) => tracing::warn!("synchronizing again: {e}"),
                result => return result,
            }
        }
    }

    async fn start_together(&self) -> Result<(), Error> {
        self.send(EnableSync::new(false)).await?;
        self.array_broadcast(Realign).await?;
        self.send(EnableSync::new(true)).await?;

        let edges = loop {
            tokio::time::sleep(START_POLL_INTERVAL).await;
            let diags = self.array_broadcast(ReadSyncDiag).await?;
            let edges: Vec<u32> = diags
                .iter()
                .filter_map(|blocks| blocks.iter().map(|diag| diag.edges.get()).min())
                .collect();
            if edges.iter().all(|&edges| edges > 0) {
                break edges;
            }
        };
        let latest = edges.iter().copied().min().unwrap_or(0);
        let status = self.send(ReadSyncStatus).await?;
        let misaligned = edges
            .iter()
            .zip(&status)
            .position(|(&edges, s)| edges - latest > MAX_EDGE_SPREAD || s.enable_late_periods != 0);
        match misaligned {
            Some(device) => Err(Error::Misaligned { device }),
            None => Ok(()),
        }
    }
}
