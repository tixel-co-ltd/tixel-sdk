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
    let mut client = Client::open(&geometry, &option).await?;

    let mut masks = geometry.output_mask_buffer();
    for (mask, device) in masks.iter_mut().zip(&geometry) {
        for (gain, position) in mask.iter_mut().zip(device.positions()) {
            if position.x > device.center().x {
                *gain = 0x80;
            }
        }
    }

    client.send(SetOutputMask { masks }).await?;

    // HIDE
    Ok(())
}
// HIDE_END
