use tixel_rs::Client;
use tixel_rs::commands::{
    ActivatePatternBank, ConfigPattern, WritePatternIntensity, WritePatternPhase,
};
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
    let phases = [-30.0f32, 30.0]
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

    let bank = PatternBank::B1;

    for (index, phases) in phases.iter().enumerate() {
        let index = index as u16;
        client
            .send((
                WritePatternPhase {
                    bank,
                    index,
                    phases,
                },
                WritePatternIntensity {
                    bank,
                    index,
                    intensities: Intensity::MAX.into(),
                },
            ))
            .await?
            .await?;
    }
    client
        .send(ConfigPattern {
            bank,
            config: SamplingConfig::from_freq(10.0 * Hz)?,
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
