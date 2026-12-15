use anyhow::Result;

use tixel_rs::Client;
use tixel_rs::commands::{
    ConfigureFociGeometry, Pattern, ReadFirmwareVersion, RestorePhaseCorrection,
    StorePhaseCorrection,
};
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::udp::TransportOption;
use tixel_rs::value::Intensity;

#[tokio::main(flavor = "multi_thread")]
async fn main() -> Result<()> {
    let geometry = Geometry::new(vec![Tixel::default()]);
    let option = TransportOption::default();
    // ANCHOR: open
    let client = Client::open(&geometry, &option).await?;
    // ANCHOR_END: open

    let phases = geometry.phase_buffer();
    // ANCHOR: api
    let num_devices = client.num_devices();
    let geometry = client.geometry();

    client.send(Pattern::new(&phases, Intensity::MAX)).await?;

    let reply = client.submit(Pattern::new(&phases, Intensity::MAX)).await?;
    reply.await?;

    let firmware = client.send(ReadFirmwareVersion).await?;
    let firmware_0 = client.device(0).send(ReadFirmwareVersion).await?;
    // ANCHOR_END: api

    // ANCHOR: controller
    client.send(StorePhaseCorrection).await?;
    client.send(RestorePhaseCorrection).await?;
    client.send(ConfigureFociGeometry).await?;
    // ANCHOR_END: controller

    let _ = (num_devices, firmware, firmware_0);
    Ok(())
}
