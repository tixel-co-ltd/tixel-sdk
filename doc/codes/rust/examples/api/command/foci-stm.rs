use std::f32::consts::PI;

use tixel_rs::commands::{
    ActivatePatternBank, ConfigFociPattern, ConfigPattern, FociStm, FociStmOption,
    WriteFociBuffer,
};
use tixel_rs::geometry::{Geometry, Tixel, offset};
use tixel_rs::units::{Hz, m, mm, s};
use tixel_rs::value::{ControlPoints, LoopBehavior, PatternBank, SamplingConfig, TransitionMode};

fn main() -> anyhow::Result<()> {
    let geometry = Geometry::new(vec![Tixel::default()]);
    let center = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm);
    let radius = 30.0 * mm;
    let num_points = 200;
    // ANCHOR: circle
    let points: Vec<ControlPoints> = (0..num_points)
        .map(|i| {
            let theta = 2.0 * PI * i as f32 / num_points as f32;
            ControlPoints::from(
                center + offset(radius * theta.cos(), radius * theta.sin(), 0.0 * mm),
            )
        })
        .collect();
    // ANCHOR_END: circle
    let config = SamplingConfig::from_freq(1.0 * Hz * num_points as f32)?;
    let bank = PatternBank::B0;
    let sound_speed = 340.0 * m / s;
    let loop_behavior = LoopBehavior::Infinite;
    let transition_mode = TransitionMode::Immediate;
    let option =
        // ANCHOR: option
        FociStmOption {
            bank,
            sound_speed,
            loop_behavior,
            transition_mode,
        }
        // ANCHOR_END: option
        ;
    // ANCHOR: api
    FociStm::new(config, &points, option);
    // ANCHOR_END: api

    let num_foci = 1;
    let coord_shift = 0;
    // ANCHOR: equivalent
    (
        ConfigFociPattern {
            num_foci,
            coord_shift,
            sound_speed: option.sound_speed,
        },
        WriteFociBuffer {
            bank: option.bank,
            start_index: 0,
            points: &points,
        },
        ConfigPattern {
            bank: option.bank,
            config,
            size: points.len(),
            loop_behavior: option.loop_behavior,
        },
        ActivatePatternBank {
            bank: option.bank,
            transition_mode: option.transition_mode,
        },
    );
    // ANCHOR_END: equivalent
    Ok(())
}
