use anyhow::Result;

use std::num::NonZeroU16;

use tixel_rs::commands::{Clear, FociStm, FociStmOption, Pattern, SetSilencer, Synchronize};
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::units::mm;
use tixel_rs::value::{ControlPoints, Intensity, SamplingConfig};
use tixel_rs::{Controller, offset};
use tixel_rs::{Interface, TransportOption};

const SAMPLES: usize = 200;
const RADIUS_MM: f32 = 30.0;
const DIVIDER: u16 = 20;

#[tokio::main]
async fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let devices: usize = match args.next() {
        Some(s) => s.parse()?,
        None => 1,
    };
    let link = TransportOption {
        iface: Interface::from(args.next().as_deref()),
        ..Default::default()
    };

    let geometry = Geometry::new(vec![Tixel::default(); devices]);
    let client = Controller::open(&geometry, &link).await?;
    client.send(Clear).await?;
    client.send(Synchronize).await?;

    println!("devices: {}", client.num_devices());

    let center = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm);
    let points: Vec<ControlPoints> = (0..SAMPLES)
        .map(|i| {
            let theta = std::f32::consts::TAU * i as f32 / SAMPLES as f32;
            ControlPoints::from(
                center
                    + offset(
                        RADIUS_MM * theta.cos() * mm,
                        RADIUS_MM * theta.sin() * mm,
                        0.0 * mm,
                    ),
            )
        })
        .collect();

    client
        .send((
            SetSilencer::disable(),
            FociStm {
                config: SamplingConfig::new(NonZeroU16::new(DIVIDER).unwrap()),
                points: &points,
                option: FociStmOption::default(),
            },
        ))
        .await?;

    println!(
        "sweeping a {SAMPLES}-sample circle of radius {RADIUS_MM} mm at {} Hz — press Ctrl+C to stop",
        40_000.0 / f32::from(DIVIDER) / SAMPLES as f32
    );
    tokio::signal::ctrl_c().await?;

    client
        .send(Pattern::new(&geometry.phase_buffer(), Intensity::MIN))
        .await?;
    Ok(())
}
