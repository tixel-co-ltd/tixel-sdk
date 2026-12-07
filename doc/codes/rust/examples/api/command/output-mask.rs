use tixel_rs::commands::SetOutputMask;
use tixel_rs::geometry::{Geometry, Tixel};

fn main() {
    let geometry = Geometry::new(vec![Tixel::default()]);

    let masks = geometry.output_mask_buffer();

    // ANCHOR: api
    SetOutputMask { masks };
    // ANCHOR_END: api
}
