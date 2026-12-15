use tixel_rs::Client;
use tixel_rs::commands::SetPulseWidthTable;
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::udp::TransportOption;
use tixel_rs::value::PulseWidth;

// HIDE
#[tokio::main(flavor = "multi_thread")]
async fn main() -> anyhow::Result<()> {
    // HIDE_END
    let geometry = Geometry::new(vec![Tixel::default()]);
    let option = TransportOption::default();
    let client = Client::open(&geometry, &option).await?;

    let mut table = SetPulseWidthTable::empty_table();
    for (width, i) in table.iter_mut().zip(0..) {
        *width = PulseWidth::from_duty(i as f32 / 255.0 / 2.0)?;
    }

    client.send(SetPulseWidthTable { table }).await?.await?;

    // HIDE
    Ok(())
}
// HIDE_END
