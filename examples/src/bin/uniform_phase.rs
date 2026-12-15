use anyhow::Result;

use tixel_rs::Controller;
use tixel_rs::commands::{Modulation, Pattern, ReadFirmwareVersion, SetSilencer};
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::value::{Intensity, Phase, SamplingConfig};
use tixel_rs::{Interface, TransportOption};

#[tokio::main]
async fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let devices: usize = match args.next() {
        Some(s) => s.parse()?,
        None => 4,
    };
    let link = TransportOption {
        iface: Interface::from(args.next().as_deref()),
        ..Default::default()
    };

    let geometry = Geometry::new(vec![Tixel::default(); devices]);

    let client = Controller::open(&geometry, &link).await?;

    println!("devices: {}", client.num_devices());
    for (i, fw) in client
        .send(ReadFirmwareVersion)
        .await?
        .await?
        .iter()
        .enumerate()
    {
        println!("device {i}: firmware version = {fw}");
    }

    let phases = geometry.phase_buffer();

    let mut modulation = tixel_rs_modulation::modulation_buffer();
    tixel_rs_modulation::constant(0xFF, &mut modulation);

    client
        .send((
            SetSilencer::disable(),
            Pattern::new(&phases, Intensity::MAX),
            Modulation::new(SamplingConfig::FREQ_4K, &modulation),
        ))
        .await?
        .await?;

    println!(
        "driving {} device(s) at phase 0x{:02X}, intensity 0x{:02X}, silencer disabled — press Ctrl+C to stop",
        devices,
        Phase::ZERO.0,
        Intensity::MAX.0
    );
    tokio::signal::ctrl_c().await?;

    client
        .send(Pattern::new(&geometry.phase_buffer(), Intensity::MIN))
        .await?
        .await?;
    Ok(())
}
