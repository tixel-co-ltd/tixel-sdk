use std::time::Duration;

use anyhow::Result;

use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::{Controller, GatewayConfig, TransportOption};

#[tokio::main(flavor = "multi_thread")]
async fn main() -> Result<()> {
    let geometry = Geometry::new(vec![Tixel::default()]);
    let controller = Controller::open(&geometry, &TransportOption::default()).await?;

    // ANCHOR: api
    let config = GatewayConfig {
        failsafe_host_timeout: Some(Duration::from_secs(1)),
        ..GatewayConfig::default()
    };
    controller.set_config(config).await?;

    let configs: Vec<GatewayConfig> = controller.read_config().await?;
    // ANCHOR_END: api

    let _ = configs;
    Ok(())
}
