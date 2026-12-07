use anyhow::Result;

use tixel_rs::commands::{Modulation, Pattern, SetSilencer};
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::units::{Hz, m, mm, s};
use tixel_rs::value::{Intensity, SamplingConfig};
use tixel_rs::{Controller, TransportOption, offset};

#[tokio::main]
async fn main() -> Result<()> {
    let geometry = Geometry::new(vec![Tixel::default()]);
    let controller = Controller::open(&geometry, &TransportOption::default()).await?;

    let target = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm);
    let wavelength = tixel_rs_pattern::wavelength(340.0 * m / s);

    // ANCHOR: pattern_intensity
    let mut emissions = geometry.pattern_buffer();
    tixel_rs_pattern::focus(
        &geometry,
        target,
        wavelength,
        &tixel_rs_pattern::FocusOption {
            intensity: Intensity(0x80),
            ..Default::default()
        },
        &mut emissions,
    );
    controller.send(Pattern::new(&emissions)).await?;
    // ANCHOR_END: pattern_intensity

    // ANCHOR: modulation
    let config = SamplingConfig::FREQ_4K;
    let mut modulation = tixel_rs_modulation::modulation_buffer();
    tixel_rs_modulation::sine(
        200 * Hz,
        &tixel_rs_modulation::SineOption {
            amplitude: 0xFF,
            offset: 0x80,
            ..Default::default()
        },
        config,
        &mut modulation,
    )?;
    controller
        .send((SetSilencer::default(), Modulation::new(config, &modulation)))
        .await?;
    // ANCHOR_END: modulation

    controller
        .send(Pattern::new(&geometry.pattern_buffer()))
        .await?;
    Ok(())
}
