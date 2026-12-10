use anyhow::Result;

use tixel_rs::commands::{Clear, FociStm, FociStmOption, Pattern, SetSilencer, Synchronize};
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

    // ANCHOR: stm
    let points = [
        ControlPoints::from(center + offset(20.0 * mm, 0.0 * mm, 0.0 * mm)),
        ControlPoints::from(center + offset(-20.0 * mm, 0.0 * mm, 0.0 * mm)),
    ];
    let config = SamplingConfig::from_freq(1.0 * Hz)?;
    controller
        .send(FociStm::new(config, &points, FociStmOption::default()))
        .await?;
    // ANCHOR_END: stm

    tokio::signal::ctrl_c().await?;

    controller
        .send(Pattern::new(&geometry.phase_buffer(), Intensity::MIN))
        .await?;
    Ok(())
}
