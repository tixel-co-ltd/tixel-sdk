use tixel_rs::geometry::{Geometry, Tixel, offset};
use tixel_rs::units::{m, mm, s};
use tixel_rs_pattern::{FocusOption, focus, wavelength};

// HIDE
fn main() {
    // HIDE_END
    let geometry = Geometry::new(vec![Tixel::default()]);

    let mut emissions = geometry.pattern_buffer();

    focus(
        &geometry,
        geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm),
        wavelength(340.0 * m / s),
        &FocusOption::default(),
        &mut emissions,
    );
    // HIDE
}
// HIDE_END
