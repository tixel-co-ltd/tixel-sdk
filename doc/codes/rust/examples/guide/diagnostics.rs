use anyhow::Result;

use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::{Controller, TransportOption};

#[tokio::main(flavor = "multi_thread")]
async fn main() -> Result<()> {
    let geometry = Geometry::new(vec![Tixel::default()]);
    let controller = Controller::open(&geometry, &TransportOption::default()).await?;

    // ANCHOR: units
    for (index, entry) in controller.units().iter().enumerate() {
        println!(
            "[{index}] unit_id = {} addr = {}",
            entry.unit_id, entry.addr
        );
    }
    // ANCHOR_END: units

    // ANCHOR: version
    for (device, fw) in controller.read_firmware_version().await?.iter().enumerate() {
        println!("device {device}: firmware = {fw}");
    }
    // ANCHOR_END: version

    // ANCHOR: heartbeat
    for (device, health) in controller.heartbeat().await?.iter().enumerate() {
        match health {
            Ok(()) => println!("device {device}: ok"),
            Err(e) => println!("device {device}: {e}"),
        }
    }
    // ANCHOR_END: heartbeat

    Ok(())
}
