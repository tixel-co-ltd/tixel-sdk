use anyhow::Result;

use tixel_rs::commands::{Modulation, Pattern, ReadFirmwareVersion, SetSilencer};
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::units::{Hz, m, mm, s};
use tixel_rs::value::{Intensity, SamplingConfig};
use tixel_rs::{Controller, offset};
use tixel_rs::{Interface, TransportOption};

#[tokio::main]
async fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let devices: usize = match args.next() {
        Some(arg) => arg.parse()?,
        None => 1,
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

    let target = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm);
    let wavelength = tixel_rs_pattern::wavelength(340.0 * m / s);
    let mut phases = geometry.phase_buffer();
    tixel_rs_pattern::focus(&geometry, target, wavelength, &mut phases);

    let config = SamplingConfig::FREQ_4K;
    let mut modulation = tixel_rs_modulation::modulation_buffer();
    tixel_rs_modulation::sine(
        150 * Hz,
        &tixel_rs_modulation::SineOption::default(),
        config,
        &mut modulation,
    )?;

    client
        .send((
            SetSilencer::default(),
            Pattern::new(&phases, Intensity::MAX),
            Modulation::new(config, &modulation),
        ))
        .await?
        .await?;

    println!(
        "emitting a 150 Hz AM focus at ({:.2}, {:.2}, {:.2}) mm — press Ctrl+C to stop",
        target.x, target.y, target.z
    );
    tokio::signal::ctrl_c().await?;

    client
        .send(Pattern::new(&geometry.phase_buffer(), Intensity::MIN))
        .await?
        .await?;
    Ok(())
}
