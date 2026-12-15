use tixel_rs::Client;
use tixel_rs::commands::SetSilencer;
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::udp::TransportOption;

// HIDE
#[tokio::main(flavor = "multi_thread")]
async fn main() -> anyhow::Result<()> {
    // HIDE_END
    let geometry = Geometry::new(vec![Tixel::default()]);
    let option = TransportOption::default();
    let client = Client::open(&geometry, &option).await?;

    client.send(SetSilencer::default()).await?.await?;

    // HIDE
    Ok(())
}
// HIDE_END
