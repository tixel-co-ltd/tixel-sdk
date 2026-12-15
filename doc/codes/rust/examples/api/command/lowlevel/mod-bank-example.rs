use tixel_rs::Client;
use tixel_rs::commands::{ActivateModulationBank, ConfigModulation, WriteModulationBuffer};
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::udp::TransportOption;
use tixel_rs::units::Hz;
use tixel_rs::value::{LoopBehavior, ModulationBank, SamplingConfig, TransitionMode};
use tixel_rs_modulation::{SineOption, modulation_buffer, sine};

// HIDE
#[tokio::main(flavor = "multi_thread")]
async fn main() -> anyhow::Result<()> {
    // HIDE_END
    let geometry = Geometry::new(vec![Tixel::default()]);
    let option = TransportOption::default();
    let client = Client::open(&geometry, &option).await?;

    let mut data = modulation_buffer();
    sine(
        150 * Hz,
        &SineOption::default(),
        SamplingConfig::FREQ_4K,
        &mut data,
    )?;

    let bank = ModulationBank::B1;

    client
        .send(WriteModulationBuffer {
            bank,
            offset: 0,
            data: &data,
        })
        .await?
        .await?;
    client
        .send(ConfigModulation {
            bank,
            config: SamplingConfig::FREQ_4K,
            size: data.len(),
            loop_behavior: LoopBehavior::Infinite,
        })
        .await?
        .await?;
    client
        .send(ActivateModulationBank {
            bank,
            transition_mode: TransitionMode::Immediate,
        })
        .await?
        .await?;

    // HIDE
    Ok(())
}
// HIDE_END
