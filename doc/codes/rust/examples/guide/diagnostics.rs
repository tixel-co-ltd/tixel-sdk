use anyhow::Result;

use tixel_rs::commands::{Heartbeat, ReadFirmwareVersion};
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::{Controller, TransportOption};

#[tokio::main(flavor = "multi_thread")]
async fn main() -> Result<()> {
    let geometry = Geometry::new(vec![Tixel::default()]);
    let controller = Controller::open(&geometry, &TransportOption::default()).await?;

    // ANCHOR: version
    let versions = controller.send(ReadFirmwareVersion).await?.await?;
    for (device, fw) in versions.iter().enumerate() {
        println!("device {device}: firmware = {fw}");
    }
    // ANCHOR_END: version

    // ANCHOR: heartbeat
    let health = controller.send(Heartbeat).await?.await?;
    for (device, health) in health.iter().enumerate() {
        match health {
            Ok(()) => println!("device {device}: ok"),
            Err(e) => println!("device {device}: {e}"),
        }
    }
    // ANCHOR_END: heartbeat

    Ok(())
}
