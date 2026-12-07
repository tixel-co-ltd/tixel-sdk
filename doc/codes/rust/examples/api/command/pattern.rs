use tixel_rs::commands::{Pattern, PatternEncoding, WritePatternFused};
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::value::{Intensity, PatternBank, PatternIntensity, TransitionMode};

fn main() {
    let geometry = Geometry::new(vec![Tixel::default()]);

    let bank = PatternBank::B0;
    let transition_mode = TransitionMode::Immediate;
    let encoding = PatternEncoding::Full;

    let phases = geometry.phase_buffer();
    let intensities = geometry.intensity_buffer();

    // ANCHOR: api
    Pattern::new(&phases, Intensity::MAX);

    Pattern::new(&phases, &intensities);

    Pattern::with_bank(bank, &phases, &intensities);

    Pattern {
        bank,
        phases: &phases,
        intensities: PatternIntensity::PerDevice(&intensities),
        transition_mode,
        encoding,
    };
    // ANCHOR_END: api

    // ANCHOR: equivalent
    WritePatternFused {
        bank,
        transition_mode,
        phases: &phases,
        intensities: PatternIntensity::PerDevice(&intensities),
    };
    // ANCHOR_END: equivalent
}
