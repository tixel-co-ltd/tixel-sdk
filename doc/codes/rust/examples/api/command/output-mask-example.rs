use tixel_rs::Client;
use tixel_rs::commands::SetOutputMask;
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::udp::TransportOption;

// HIDE
#[tokio::main(flavor = "multi_thread")]
async fn main() -> anyhow::Result<()> {
    // HIDE_END
    let geometry = Geometry::new(vec![Tixel::default()]);
    let option = TransportOption::default();
    let client = Client::open(&geometry, &option).await?;

    let mut masks = geometry.output_mask_buffer();
    for (mask, device) in masks.iter_mut().zip(&geometry) {
        for (on, position) in mask.iter_mut().zip(device.positions()) {
            *on = position.x <= device.center().x;
        }
    }

    client.send(SetOutputMask { masks }).await?.await?;

    // HIDE
    Ok(())
}
// HIDE_END
