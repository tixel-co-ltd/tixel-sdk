use tixel_rs::Client;
use tixel_rs::commands::{RestorePhaseCorrection, SetPhaseCorrection};
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::udp::TransportOption;

// HIDE
#[tokio::main(flavor = "multi_thread")]
async fn main() -> anyhow::Result<()> {
    // HIDE_END
    let geometry = Geometry::new(vec![Tixel::default()]);
    let option = TransportOption::default();
    let client = Client::open(&geometry, &option).await?;

    let phases = geometry.phase_buffer();

    client.send(SetPhaseCorrection { phases }).await?.await?;
    // ANCHOR: store
    client.controller().store_phase_correction().await?;
    // ANCHOR_END: store

    // ANCHOR: restore
    client.send(RestorePhaseCorrection).await?.await?;
    // ANCHOR_END: restore

    // HIDE
    Ok(())
}
// HIDE_END
