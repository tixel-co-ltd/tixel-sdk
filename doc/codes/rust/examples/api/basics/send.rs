use anyhow::Result;

use tixel_rs::Client;
use tixel_rs::commands::{Command, Modulation, Pattern, SetSilencer, each};
use tixel_rs::geometry::{Geometry, Tixel, offset};
use tixel_rs::udp::TransportOption;
use tixel_rs::units::{Hz, m, mm, s};
use tixel_rs::value::{Intensity, SamplingConfig};
use tixel_rs_modulation::{SineOption, modulation_buffer, sine};
use tixel_rs_pattern::{focus, wavelength};

#[tokio::main(flavor = "multi_thread")]
async fn main() -> Result<()> {
    let geometry = Geometry::new(vec![Tixel::default(), Tixel::default()]);
    let option = TransportOption::default();
    let client = Client::open(&geometry, &option).await?;

    let wavelength = wavelength(340.0 * m / s);

    let left_target = geometry.center() + offset(-40.0 * mm, 0.0 * mm, 150.0 * mm);
    let mut left = geometry.phase_buffer();
    focus(&geometry, left_target, wavelength, &mut left);

    let right_target = geometry.center() + offset(40.0 * mm, 0.0 * mm, 150.0 * mm);
    let mut right = geometry.phase_buffer();
    focus(&geometry, right_target, wavelength, &mut right);

    let mut modulation = modulation_buffer();
    sine(
        150 * Hz,
        &SineOption::default(),
        SamplingConfig::FREQ_4K,
        &mut modulation,
    )?;

    // ANCHOR: api
    client.send(SetSilencer::default()).await?.await?;

    client
        .send(Pattern::new(&left, Intensity::MAX))
        .await?
        .await?;

    client
        .send((
            SetSilencer::default(),
            Pattern::new(&left, Intensity::MAX),
            Modulation::new(SamplingConfig::FREQ_4K, &modulation),
        ))
        .await?
        .await?;
    // ANCHOR_END: api

    // ANCHOR: streaming
    let pattern_reply = client.send(Pattern::new(&left, Intensity::MAX)).await?;
    let modulation_reply = client
        .send(Modulation::new(SamplingConfig::FREQ_4K, &modulation))
        .await?;
    pattern_reply.await?;
    modulation_reply.await?;
    // ANCHOR_END: streaming

    // ANCHOR: each
    client
        .send(each(|device| {
            Some(if device.idx() % 2 == 0 {
                Pattern::new(&left, Intensity::MAX)
            } else {
                Pattern::new(&right, Intensity::MAX)
            })
        }))
        .await?
        .await?;
    // ANCHOR_END: each

    // ANCHOR: each_boxed
    client
        .send(each(|device| {
            Some(if device.idx() % 2 == 0 {
                Pattern::new(&left, Intensity::MAX).boxed()
            } else {
                SetSilencer::default().boxed()
            })
        }))
        .await?
        .await?;
    // ANCHOR_END: each_boxed

    Ok(())
}
