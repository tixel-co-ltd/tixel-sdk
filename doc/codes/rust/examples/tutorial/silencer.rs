use std::f32::consts::TAU;
use std::time::Duration;

use anyhow::Result;

use tixel_rs::commands::{
    Clear, FixedCompletionTime, FociStm, FociStmOption, Pattern, SetSilencer, Synchronize,
};
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::units::{Hz, mm};
use tixel_rs::value::{ControlPoints, Intensity, SamplingConfig};
use tixel_rs::{Controller, TransportOption, offset};

#[tokio::main]
async fn main() -> Result<()> {
    let geometry = Geometry::new(vec![Tixel::default()]);
    let controller = Controller::open(&geometry, &TransportOption::default()).await?;
    controller.send(Clear).await?;
    controller.send(Synchronize).await?;
    controller.send(SetSilencer::default()).await?;

    let center = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm);
    let radius = 30.0;

    // ANCHOR: disable
    let circle = |n: usize| -> Vec<ControlPoints> {
        (0..n)
            .map(|i| {
                let theta = TAU * i as f32 / n as f32;
                ControlPoints::from(
                    center
                        + offset(
                            radius * theta.cos() * mm,
                            radius * theta.sin() * mm,
                            0.0 * mm,
                        ),
                )
            })
            .collect()
    };

    let foci = circle(20);
    controller
        .send((
            SetSilencer::disable(),
            FociStm::new(
                SamplingConfig::from_freq(50.0 * Hz * foci.len() as f32)?,
                &foci,
                FociStmOption::default(),
            ),
        ))
        .await?;
    // ANCHOR_END: disable

    // ANCHOR: err
    let foci = circle(40);
    controller
        .send((
            SetSilencer::default(),
            FociStm::new(
                SamplingConfig::from_freq(50.0 * Hz * foci.len() as f32)?,
                &foci,
                FociStmOption::default(),
            ),
        ))
        .await?;
    // ANCHOR_END: err

    // ANCHOR: workaround
    let foci = circle(40);
    controller
        .send((
            SetSilencer::new(FixedCompletionTime {
                intensity: Duration::from_micros(500),
                phase: Duration::from_micros(500),
                strict_mode: true,
            }),
            FociStm::new(
                SamplingConfig::from_freq(50.0 * Hz * foci.len() as f32)?,
                &foci,
                FociStmOption::default(),
            ),
        ))
        .await?;
    // ANCHOR_END: workaround

    controller
        .send(Pattern::new(&geometry.phase_buffer(), Intensity::MIN))
        .await?;
    Ok(())
}
