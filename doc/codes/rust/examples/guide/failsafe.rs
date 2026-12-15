use std::time::Duration;

use anyhow::Result;

use tixel_rs::commands::{ReleaseFailsafe, SetConfig};
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::{Client, FirmwareConfig, TransportOption};

#[tokio::main(flavor = "multi_thread")]
async fn main() -> Result<()> {
    let geometry = Geometry::new(vec![Tixel::default()]);
    // ANCHOR: keepalive
    let option = TransportOption {
        heartbeat_interval: Some(Duration::from_millis(100)),
        ..TransportOption::default()
    };
    let client = Client::open(&geometry, &option).await?;
    // ANCHOR_END: keepalive

    // ANCHOR: config
    client
        .send(SetConfig(FirmwareConfig {
            failsafe_host_timeout: Some(Duration::from_millis(500)),
            failsafe_ptp_unlock_timeout: Some(Duration::from_secs(3)),
            ..FirmwareConfig::default()
        }))
        .await?
        .await?;
    // ANCHOR_END: config

    // ANCHOR: release
    client.send(ReleaseFailsafe).await?.await?;
    // ANCHOR_END: release

    Ok(())
}
