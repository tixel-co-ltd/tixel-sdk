use std::time::Duration;

use anyhow::Result;

use tixel_rs::commands::{Clear, Pattern, SetSilencer, Synchronize};
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::units::{m, mm, s};
use tixel_rs::value::Intensity;
use tixel_rs::{Controller, TransportOption, offset};

#[tokio::main]
async fn main() -> Result<()> {
    let geometry = Geometry::new(vec![Tixel::default()]);
    let controller = Controller::open(&geometry, &TransportOption::default()).await?;
    controller.send(Clear).await?;
    controller.send(Synchronize).await?;
    controller.send(SetSilencer::default()).await?;

    let center = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm);
    let wavelength = tixel_rs_pattern::wavelength(340.0 * m / s);

    // ANCHOR: loop
    let mut phases = geometry.phase_buffer();
    loop {
        for sign in [1.0_f32, -1.0] {
            let target = center + offset((sign * 20.0) * mm, 0.0 * mm, 0.0 * mm);
            tixel_rs_pattern::focus(&geometry, target, wavelength, &mut phases);
            controller
                .send(Pattern::new(&phases, Intensity::MAX))
                .await?;
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    }
    // ANCHOR_END: loop
}
