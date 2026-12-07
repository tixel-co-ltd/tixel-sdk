use tixel_rs::commands::{
    ActivatePatternBank, ConfigPattern, PatternEncoding, PatternStm, PatternStmOption,
    WritePatternIntensity, WritePatternPhase,
};
use tixel_rs::geometry::{Geometry, Tixel, offset};
use tixel_rs::units::{Hz, m, mm, s};
use tixel_rs::value::{Intensity, LoopBehavior, PatternBank, SamplingConfig, TransitionMode};
use tixel_rs_pattern::{focus, wavelength};

const NUM_POINTS: usize = 200;
const RADIUS_MM: f32 = 30.0;

fn main() -> anyhow::Result<()> {
    let geometry = Geometry::new(vec![Tixel::default()]);

    let center = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm);
    let wavelength = wavelength(340.0 * m / s);
    let phases = (0..NUM_POINTS)
        .map(|i| {
            let theta = 2.0 * std::f32::consts::PI * i as f32 / NUM_POINTS as f32;
            let target = center
                + offset(
                    RADIUS_MM * theta.cos() * mm,
                    RADIUS_MM * theta.sin() * mm,
                    0.0 * mm,
                );
            let mut buffer = geometry.phase_buffer();
            focus(&geometry, target, wavelength, &mut buffer);
            buffer
        })
        .collect::<Vec<_>>();
    let intensities = Intensity::MAX;
    let config = SamplingConfig::from_freq(1.0 * Hz * NUM_POINTS as f32)?;
    let bank = PatternBank::B0;
    let loop_behavior = LoopBehavior::Infinite;
    let transition_mode = TransitionMode::Immediate;
    let encoding = PatternEncoding::Full;
    let option =
        // ANCHOR: option
        PatternStmOption {
            bank,
            loop_behavior,
            transition_mode,
            encoding,
        }
        // ANCHOR_END: option
        ;
    // ANCHOR: api
    PatternStm::new(config, &phases, intensities, option);
    // ANCHOR_END: api

    // ANCHOR: equivalent
    let mut commands = Vec::new();
    for (index, phases) in phases.iter().enumerate() {
        commands.push((
            WritePatternPhase {
                bank: option.bank,
                index: index as u16,
                phases,
            },
            WritePatternIntensity {
                bank: option.bank,
                index: index as u16,
                intensities: intensities.into(),
            },
        ));
    }
    (
        commands,
        ConfigPattern {
            bank: option.bank,
            config,
            size: phases.len(),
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
