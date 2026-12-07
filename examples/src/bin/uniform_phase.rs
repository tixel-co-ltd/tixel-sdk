use anyhow::Result;

use tixel_rs::Controller;
use tixel_rs::commands::{Modulation, Pattern, SetSilencer};
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::value::{Emission, Intensity, Phase, SamplingConfig};
use tixel_rs::{Interface, TransportOption};

#[tokio::main]
async fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let units: usize = match args.next() {
        Some(s) => s.parse()?,
        None => 4,
    };
    let link = TransportOption {
        iface: Interface::from(args.next().as_deref()),
        ..Default::default()
    };

    let geometry = Geometry::new(vec![Tixel::default(); units]);

    let client = Controller::open(&geometry, &link).await?;

    println!("devices: {}", client.num_devices());
    for (i, fw) in client.read_firmware_version().await?.iter().enumerate() {
        println!("unit[{i}] gateway firmware version: {fw}");
    }

    let emission = Emission {
        phase: Phase::ZERO,
        intensity: Intensity::MAX,
    };
    let mut emissions = geometry.pattern_buffer();
    emissions.iter_mut().for_each(|dst| dst.fill(emission));

    let mut modulation = tixel_rs_modulation::modulation_buffer();
    tixel_rs_modulation::constant(0xFF, &mut modulation);

    client
        .send((
            SetSilencer::disable(),
            Pattern::new(&emissions),
            Modulation::new(SamplingConfig::FREQ_4K, &modulation),
        ))
        .await?;

    println!(
        "driving {} unit(s) at phase 0x{:02X}, intensity 0x{:02X}, silencer disabled — press Ctrl+C to stop",
        units, emission.phase.0, emission.intensity.0
    );
    tokio::signal::ctrl_c().await?;

    client
        .send(Pattern::new(&geometry.pattern_buffer()))
        .await?;
    Ok(())
}
