use std::f32::consts::TAU;

use anyhow::Result;

use tixel_rs::commands::{Clear, FociStm, FociStmOption, Pattern, SetSilencer, Synchronize};
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::units::{Hz, mm};
use tixel_rs::value::{ControlPoints, Intensity, PatternBank, SamplingConfig};
use tixel_rs::{Controller, TransportOption, offset};

#[tokio::main]
async fn main() -> Result<()> {
    let geometry = Geometry::new(vec![Tixel::default()]);
    let controller = Controller::open(&geometry, &TransportOption::default()).await?;
    controller.send(Clear).await?;
    controller.send(Synchronize).await?;
    controller.send(SetSilencer::default()).await?;

    let center = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm);
    let circle = |radius: f32| -> Vec<ControlPoints> {
        (0..20)
            .map(|i| {
                let theta = TAU * i as f32 / 20.0;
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
    let config = SamplingConfig::from_freq(50.0 * Hz * 20.0)?;

    // ANCHOR: switch
    let small = circle(20.0);
    controller
        .send(FociStm::new(
            config,
            &small,
            FociStmOption {
                bank: PatternBank::B0,
                ..Default::default()
            },
        ))
        .await?;

    let large = circle(40.0);
    controller
        .send(FociStm::new(
            config,
            &large,
            FociStmOption {
                bank: PatternBank::B1,
                ..Default::default()
            },
        ))
        .await?;
    // ANCHOR_END: switch

    controller
        .send(Pattern::new(&geometry.phase_buffer(), Intensity::MIN))
        .await?;
    Ok(())
}
