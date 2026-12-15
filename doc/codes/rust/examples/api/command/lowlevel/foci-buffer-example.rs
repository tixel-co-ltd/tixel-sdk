use std::f32::consts::PI;

use tixel_rs::Client;
use tixel_rs::commands::{ActivatePatternBank, ConfigFociPattern, ConfigPattern, WriteFociBuffer};
use tixel_rs::geometry::{Geometry, Tixel, offset};
use tixel_rs::udp::TransportOption;
use tixel_rs::units::{Hz, m, mm, s};
use tixel_rs::value::{ControlPoints, LoopBehavior, PatternBank, SamplingConfig, TransitionMode};

// HIDE
#[tokio::main(flavor = "multi_thread")]
async fn main() -> anyhow::Result<()> {
    // HIDE_END
    let geometry = Geometry::new(vec![Tixel::default()]);
    let option = TransportOption::default();
    let client = Client::open(&geometry, &option).await?;

    let center = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm);
    let points: Vec<ControlPoints> = (0..200)
        .map(|i| {
            let theta = 2.0 * PI * i as f32 / 200.0;
            ControlPoints::from(
                center + offset(30.0 * mm * theta.cos(), 30.0 * mm * theta.sin(), 0.0 * mm),
            )
        })
        .collect();

    let bank = PatternBank::B0;

    client
        .send(ConfigFociPattern {
            num_foci: 1,
            coord_shift: 0,
            sound_speed: 340.0 * m / s,
        })
        .await?
        .await?;
    client
        .send(WriteFociBuffer {
            bank,
            start_index: 0,
            points: &points,
        })
        .await?
        .await?;
    client
        .send(ConfigPattern {
            bank,
            config: SamplingConfig::from_freq(1.0 * Hz * points.len() as f32)?,
            size: points.len(),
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
