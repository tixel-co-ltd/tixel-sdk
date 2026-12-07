use tixel_rs::Client;
use tixel_rs::commands::{
    ActivatePatternBank, ConfigPattern, EmissionComponent, WritePatternComponent,
};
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
    let samples = [-30.0f32, 30.0]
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

    let bank = PatternBank::B1;

    for (index, emissions) in samples.iter().enumerate() {
        for component in [EmissionComponent::Phase, EmissionComponent::Intensity] {
            client
                .send(WritePatternComponent {
                    component,
                    bank,
                    index: index as u16,
                    emissions,
                })
                .await?;
        }
    }
    client
        .send(ConfigPattern {
            bank,
            config: SamplingConfig::from_freq(10.0 * Hz)?,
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
