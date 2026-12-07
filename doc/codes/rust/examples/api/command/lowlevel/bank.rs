use tixel_rs::commands::{
    ActivatePatternBank, ConfigPattern, EmissionComponent, WritePatternComponent,
    WritePatternFused, WritePatternPacked,
};
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::value::{LoopBehavior, PatternBank, SamplingConfig, TransitionMode};

fn main() {
    let geometry = Geometry::new(vec![Tixel::default()]);

    let bank = PatternBank::B0;
    let index = 0;
    let buffer = geometry.pattern_buffer();
    let emissions = &buffer;
    let component = EmissionComponent::Phase;
    // ANCHOR: write
    WritePatternComponent {
        component,
        bank,
        index,
        emissions,
    };
    // ANCHOR_END: write

    // ANCHOR: packed
    WritePatternPacked {
        bank,
        index,
        emissions,
    };
    // ANCHOR_END: packed

    let transition_mode = TransitionMode::Immediate;
    // ANCHOR: fused
    WritePatternFused {
        bank,
        transition_mode,
        emissions,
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
