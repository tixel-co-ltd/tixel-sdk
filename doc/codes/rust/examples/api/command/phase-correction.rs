use tixel_rs::commands::SetPhaseCorrection;
use tixel_rs::geometry::{Geometry, Tixel};

fn main() {
    let geometry = Geometry::new(vec![Tixel::default()]);

    let phases = geometry.phase_buffer();

    // ANCHOR: api
    SetPhaseCorrection { phases };
    // ANCHOR_END: api
}
