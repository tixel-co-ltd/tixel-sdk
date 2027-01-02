use clap::Parser;
use tixel_rs::{
    Client, ClientOption, Interface,
    command::{Modulation, Pattern, ReadFirmwareVersion},
    geometry::{Geometry, Tixel, offset},
    units::{Hz, m, mm, s},
    value::{Intensity, SamplingConfig},
};
use tixel_rs_modulation::SineOption;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use tixel_examples::Args;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args = Args::parse();

    tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer())
        .with(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let geometry = Geometry::new(vec![Tixel::default(); args.devices]);
    let iface = match args.interface {
        Some(interface) => interface.into(),
        None => Interface::Auto,
    };
    let client = Client::open(
        &geometry,
        ClientOption {
            iface,
            ..Default::default()
        },
    )
    .await?;

    println!("Client initialized successfully");

    for (i, firmware_version) in client.send(ReadFirmwareVersion).await?.iter().enumerate() {
        println!("Device[{}]: {}", i, firmware_version);
    }

    let wavelength = tixel_rs_pattern::wavelength(340.0 * m / s);
    let target = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm);
    let mut phases = geometry.phase_buffer();
    tixel_rs_pattern::focus(&geometry, target, wavelength, &mut phases);

    let mut modulation = tixel_rs_modulation::modulation_buffer();
    tixel_rs_modulation::sine(
        200.0 * Hz,
        &SineOption::default(),
        SamplingConfig::FREQ_4K,
        &mut modulation,
    )?;

    client
        .send(Modulation::new(SamplingConfig::FREQ_4K, &modulation))
        .await?;
    client.send(Pattern::new(&phases, Intensity::MAX)).await?;

    println!("Focusing 150 mm above the center with a 200 Hz sine. Press Ctrl+C to stop");
    tokio::signal::ctrl_c().await?;

    client.send(Pattern::new(&phases, Intensity::MIN)).await?;

    Ok(())
}
