use std::time::Duration;

use anyhow::Result;

use tixel_rs::commands::ReleaseFailsafe;
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::{Client, GatewayConfig, TransportOption};

#[tokio::main(flavor = "multi_thread")]
async fn main() -> Result<()> {
    let geometry = Geometry::new(vec![Tixel::default()]);
    let mut client = Client::open(&geometry, &TransportOption::default()).await?;

    // ANCHOR: config
    client
        .controller()
        .set_config(GatewayConfig {
            failsafe_host_timeout: Some(Duration::from_millis(500)),
            failsafe_ptp_unlock_timeout: Some(Duration::from_secs(3)),
            ..GatewayConfig::default()
        })
        .await?;
    // ANCHOR_END: config

    // ANCHOR: keepalive
    let controller = client.controller().clone();
    let keepalive = tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_millis(100)).await;
            if let Err(e) = controller.read_firmware_version().await {
                eprintln!("keepalive failed: {e}");
            }
        }
    });
    // ANCHOR_END: keepalive

    // ANCHOR: release
    client.send(ReleaseFailsafe).await?;
    // ANCHOR_END: release

    keepalive.abort();
    Ok(())
}
