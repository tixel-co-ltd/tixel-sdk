use tixel_rs::Client;
use tixel_rs::commands::{ActivatePatternBank, ConfigPattern, WritePatternPacked};
use tixel_rs::geometry::{Geometry, Tixel, offset};
use tixel_rs::udp::TransportOption;
use tixel_rs::units::{Hz, m, mm, s};
use tixel_rs::value::{Intensity, LoopBehavior, PatternBank, SamplingConfig, TransitionMode};
use tixel_rs_pattern::{focus, wavelength};

// HIDE
#[tokio::main(flavor = "multi_thread")]
async fn main() -> anyhow::Result<()> {
    // HIDE_END
    let geometry = Geometry::new(vec![Tixel::default()]);
    let option = TransportOption::default();
    let client = Client::open(&geometry, &option).await?;

    let wavelength = wavelength(340.0 * m / s);
    let phases = [-30.0f32, -10.0, 10.0, 30.0]
        .iter()
        .map(|&x| {
            let mut buffer = geometry.phase_buffer();
            focus(
                &geometry,
                geometry.center() + offset(x * mm, 0.0 * mm, 150.0 * mm),
                wavelength,
                &mut buffer,
            );
            buffer
        })
        .collect::<Vec<_>>();

    let bank = PatternBank::B0;

    client
        .send(
            phases
                .iter()
                .enumerate()
                .map(|(index, phases)| WritePatternPacked {
                    bank,
                    index: index as u16,
                    phases,
                    intensities: Intensity::MAX.into(),
                })
                .collect::<Vec<_>>(),
        )
        .await?
        .await?;
    client
        .send(ConfigPattern {
            bank,
            config: SamplingConfig::from_freq(1.0 * Hz * phases.len() as f32)?,
            size: phases.len(),
            loop_behavior: LoopBehavior::Infinite,
        })
        .await?
        .await?;
    client
        .send(ActivatePatternBank {
            bank,
            transition_mode: TransitionMode::Immediate,
        })
        .await?
        .await?;

    // HIDE
    Ok(())
}
// HIDE_END
