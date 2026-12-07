use tixel_rs::commands::{Pattern, PatternEncoding, WritePatternFused};
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::value::{PatternBank, TransitionMode};

fn main() {
    let geometry = Geometry::new(vec![Tixel::default()]);

    let bank = PatternBank::B0;
    let transition_mode = TransitionMode::Immediate;
    let encoding = PatternEncoding::Full;

    let emissions = geometry.pattern_buffer();

    // ANCHOR: api
    Pattern::new(&emissions);

    Pattern::with_bank(bank, &emissions);

    Pattern {
        bank,
        emissions: &emissions,
        transition_mode,
        encoding,
    };
    // ANCHOR_END: api

    // ANCHOR: equivalent
    WritePatternFused {
        bank,
        transition_mode,
        emissions: &emissions,
    };
    // ANCHOR_END: equivalent
}
