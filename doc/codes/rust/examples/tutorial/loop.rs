use std::f32::consts::TAU;
use std::num::NonZeroU16;

use anyhow::Result;

use tixel_rs::commands::{Clear, FociStm, FociStmOption, Pattern, SetSilencer, Synchronize};
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::units::{Hz, mm};
use tixel_rs::value::{
    ControlPoints, Intensity, LoopBehavior, PatternBank, SamplingConfig, TransitionMode,
};
use tixel_rs::{Controller, TransportOption, offset};

#[tokio::main]
async fn main() -> Result<()> {
    let geometry = Geometry::new(vec![Tixel::default()]);
    let controller = Controller::open(&geometry, &TransportOption::default()).await?;
    controller.send(Clear).await?;
    controller.send(Synchronize).await?;
    controller.send(SetSilencer::default()).await?;

    let center = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm);
    let foci: Vec<ControlPoints> = (0..20)
        .map(|i| {
            let theta = TAU * i as f32 / 20.0;
            ControlPoints::from(
                center + offset(30.0 * theta.cos() * mm, 30.0 * theta.sin() * mm, 0.0 * mm),
            )
        })
        .collect();
    let config = SamplingConfig::from_freq(50.0 * Hz * foci.len() as f32)?;

    // ANCHOR: infinite
    controller
        .send(FociStm::new(config, &foci, FociStmOption::default()))
        .await?;
    // ANCHOR_END: infinite

    // ANCHOR: finite
    controller
        .send(FociStm::new(
            config,
            &foci,
            FociStmOption {
                bank: PatternBank::B1,
                loop_behavior: LoopBehavior::Finite(NonZeroU16::new(3).unwrap()),
                transition_mode: TransitionMode::SyncIdx,
                ..Default::default()
            },
        ))
        .await?;
    // ANCHOR_END: finite

    controller
        .send(Pattern::new(&geometry.phase_buffer(), Intensity::MIN))
        .await?;
    Ok(())
}
