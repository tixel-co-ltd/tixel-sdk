use tixel_rs::Client;
use tixel_rs::commands::Modulation;
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::udp::TransportOption;
use tixel_rs::units::Hz;
use tixel_rs::value::SamplingConfig;
use tixel_rs_modulation::{SineOption, modulation_buffer, sine};

// HIDE
#[tokio::main(flavor = "multi_thread")]
async fn main() -> anyhow::Result<()> {
    // HIDE_END
    let geometry = Geometry::new(vec![Tixel::default()]);
    let option = TransportOption::default();
    let client = Client::open(&geometry, &option).await?;

    let config = SamplingConfig::FREQ_4K;
    let mut data = modulation_buffer();
    sine(150 * Hz, &SineOption::default(), config, &mut data)?;

    client.send(Modulation::new(config, &data)).await?.await?;

    // HIDE
    Ok(())
}
// HIDE_END
