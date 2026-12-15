use anyhow::Result;

use std::num::NonZeroU16;
use std::time::Instant;

use tixel_rs::commands::{Pattern, PatternStm, PatternStmOption, SetSilencer};
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::units::{m, mm, s};
use tixel_rs::value::{Intensity, PatternBank, Phase, SamplingConfig};
use tixel_rs::{Controller, offset};
use tixel_rs::{Interface, TransportOption};

const SAMPLES: usize = 1000;
const UPDATES: usize = 10;
const DIVIDER: u16 = 40;

fn circle(geometry: &Geometry, radius_mm: f32) -> Vec<Vec<Vec<Phase>>> {
    let center = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm);
    let wavelength = tixel_rs_pattern::wavelength(340.0 * m / s);
    (0..SAMPLES)
        .map(|i| {
            let theta = std::f32::consts::TAU * i as f32 / SAMPLES as f32;
            let target = center
                + offset(
                    radius_mm * theta.cos() * mm,
                    radius_mm * theta.sin() * mm,
                    0.0 * mm,
                );
            let mut phases = geometry.phase_buffer();
            tixel_rs_pattern::focus(geometry, target, wavelength, &mut phases);
            phases
        })
        .collect()
}

fn stm(phases: &[Vec<Vec<Phase>>], update: usize) -> PatternStm<'_> {
    PatternStm::new(
        SamplingConfig::new(NonZeroU16::new(DIVIDER).unwrap()),
        phases,
        Intensity::MAX,
        PatternStmOption {
            bank: if update.is_multiple_of(2) {
                PatternBank::B0
            } else {
                PatternBank::B1
            },
            ..Default::default()
        },
    )
}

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

    let circles: Vec<_> = (0..UPDATES)
        .map(|update| circle(&geometry, 10.0 + 2.0 * update as f32))
        .collect();

    client.send(SetSilencer::default()).await?.await?;

    let start = Instant::now();
    for (update, phases) in circles.iter().enumerate() {
        client.send(stm(phases, update)).await?.await?;
    }
    println!(
        "stop-and-wait: {UPDATES} updates of {SAMPLES} samples in {:?}",
        start.elapsed()
    );

    let start = Instant::now();
    let mut replies = Vec::with_capacity(UPDATES);
    for (update, phases) in circles.iter().enumerate() {
        replies.push(client.send(stm(phases, update)).await?);
    }
    for reply in replies {
        reply.await?;
    }
    println!(
        "streaming: {UPDATES} updates of {SAMPLES} samples in {:?}",
        start.elapsed()
    );

    println!("sweeping the last circle — press Ctrl+C to stop");
    tokio::signal::ctrl_c().await?;

    client
        .send(Pattern::new(&geometry.phase_buffer(), Intensity::MIN))
        .await?
        .await?;
    Ok(())
}
