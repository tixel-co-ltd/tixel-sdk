use tixel_rs::geometry::{Geometry, Tixel, Vector3};
use tixel_rs::units::{m, s};
use tixel_rs_pattern::{plane, wavelength};

// HIDE
fn main() {
    // HIDE_END
    let geometry = Geometry::new(vec![Tixel::default()]);

    let mut phases = geometry.phase_buffer();

    plane(
        &geometry,
        Vector3::z_axis(),
        wavelength(340.0 * m / s),
        &mut phases,
    );
    // HIDE
}
// HIDE_END
