use tixel_rs::commands::{
    ActivatePatternBank, ConfigPattern, WritePatternFused, WritePatternIntensity,
    WritePatternPacked, WritePatternPhase,
};
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::value::{
    LoopBehavior, PatternBank, PatternIntensity, SamplingConfig, TransitionMode,
};

fn main() {
    let geometry = Geometry::new(vec![Tixel::default()]);

    let bank = PatternBank::B0;
    let index = 0;
    let phase_buffer = geometry.phase_buffer();
    let intensity_buffer = geometry.intensity_buffer();
    let phases = &phase_buffer;
    let intensities = PatternIntensity::from(&intensity_buffer);
    // ANCHOR: write
    WritePatternPhase {
        bank,
        index,
        phases,
    };
    WritePatternIntensity {
        bank,
        index,
        intensities,
    };
    // ANCHOR_END: write

    // ANCHOR: packed
    WritePatternPacked {
        bank,
        index,
        phases,
        intensities,
    };
    // ANCHOR_END: packed

    let transition_mode = TransitionMode::Immediate;
    // ANCHOR: fused
    WritePatternFused {
        bank,
        transition_mode,
        phases,
        intensities,
    };
    // ANCHOR_END: fused

    let config = SamplingConfig::FREQ_4K;
    let size = 1;
    let loop_behavior = LoopBehavior::Infinite;
    // ANCHOR: config
    ConfigPattern {
        bank,
        config,
        size,
        loop_behavior,
    };
    // ANCHOR_END: config

    // ANCHOR: change
    ActivatePatternBank {
        bank,
        transition_mode,
    };
    // ANCHOR_END: change
}
