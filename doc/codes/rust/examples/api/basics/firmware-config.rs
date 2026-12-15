use std::time::Duration;

use anyhow::Result;

use tixel_rs::commands::{ReadConfig, SetConfig};
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::{Controller, FirmwareConfig, TransportOption};

#[tokio::main(flavor = "multi_thread")]
async fn main() -> Result<()> {
    let geometry = Geometry::new(vec![Tixel::default()]);
    let controller = Controller::open(&geometry, &TransportOption::default()).await?;

    // ANCHOR: api
    let config = FirmwareConfig {
        failsafe_host_timeout: Some(Duration::from_secs(1)),
        ..FirmwareConfig::default()
    };
    controller.send(SetConfig(config)).await?.await?;

    let configs: Vec<FirmwareConfig> = controller.send(ReadConfig).await?.await?;
    // ANCHOR_END: api

    let _ = configs;
    Ok(())
}
