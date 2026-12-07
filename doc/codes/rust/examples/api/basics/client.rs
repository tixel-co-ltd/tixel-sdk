use anyhow::Result;

use tixel_rs::Client;
use tixel_rs::commands::Pattern;
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::udp::TransportOption;
use tixel_rs::value::Intensity;

#[tokio::main(flavor = "multi_thread")]
async fn main() -> Result<()> {
    let geometry = Geometry::new(vec![Tixel::default()]);
    let option = TransportOption::default();
    // ANCHOR: open
    let mut client = Client::open(&geometry, &option).await?;
    // ANCHOR_END: open

    let phases = geometry.phase_buffer();
    // ANCHOR: api
    let num_devices = client.num_devices();
    let geometry = client.geometry();

    let firmware = client.read_firmware_version().await?;

    client.send(Pattern::new(&phases, Intensity::MAX)).await?;
    client
        .send_streaming(Pattern::new(&phases, Intensity::MAX))
        .await?;

    let controller = client.controller();
    // ANCHOR_END: api

    // ANCHOR: controller
    controller.store_phase_correction().await?;
    controller.restore_phase_correction().await?;
    controller.configure_foci_geometry().await?;
    // ANCHOR_END: controller

    let _ = (num_devices, firmware);
    Ok(())
}
