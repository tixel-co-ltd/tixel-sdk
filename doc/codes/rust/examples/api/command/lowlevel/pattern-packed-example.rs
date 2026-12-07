use tixel_rs::Client;
use tixel_rs::commands::{ActivatePatternBank, ConfigPattern, WritePatternPacked};
use tixel_rs::geometry::{Geometry, Tixel, offset};
use tixel_rs::udp::TransportOption;
use tixel_rs::units::{Hz, m, mm, s};
use tixel_rs::value::{LoopBehavior, PatternBank, SamplingConfig, TransitionMode};
use tixel_rs_pattern::{FocusOption, focus, wavelength};

// HIDE
#[tokio::main(flavor = "multi_thread")]
async fn main() -> anyhow::Result<()> {
    // HIDE_END
    let geometry = Geometry::new(vec![Tixel::default()]);
    let option = TransportOption::default();
    let mut client = Client::open(&geometry, &option).await?;

    let wavelength = wavelength(340.0 * m / s);
    let samples = [-30.0f32, -10.0, 10.0, 30.0]
        .iter()
        .map(|&x| {
            let mut buffer = geometry.pattern_buffer();
            focus(
                &geometry,
                geometry.center() + offset(x * mm, 0.0 * mm, 150.0 * mm),
                wavelength,
                &FocusOption::default(),
                &mut buffer,
            );
            buffer
        })
        .collect::<Vec<_>>();

    let bank = PatternBank::B0;

    client
        .send(
            samples
                .iter()
                .enumerate()
                .map(|(index, emissions)| WritePatternPacked {
                    bank,
                    index: index as u16,
                    emissions,
                })
                .collect::<Vec<_>>(),
        )
        .await?;
    client
        .send(ConfigPattern {
            bank,
            config: SamplingConfig::from_freq(1.0 * Hz * samples.len() as f32)?,
            size: samples.len(),
            loop_behavior: LoopBehavior::Infinite,
        })
        .await?;
    client
        .send(ActivatePatternBank {
            bank,
            transition_mode: TransitionMode::Immediate,
        })
        .await?;

    // HIDE
    Ok(())
}
// HIDE_END
