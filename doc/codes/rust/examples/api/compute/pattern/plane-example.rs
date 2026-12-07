use tixel_rs::geometry::{Geometry, Tixel, Vector3};
use tixel_rs::units::{m, s};
use tixel_rs_pattern::{PlaneOption, plane, wavelength};

// HIDE
fn main() {
    // HIDE_END
    let geometry = Geometry::new(vec![Tixel::default()]);

    let mut emissions = geometry.pattern_buffer();

    plane(
        &geometry,
        Vector3::z_axis(),
        wavelength(340.0 * m / s),
        &PlaneOption::default(),
        &mut emissions,
    );
    // HIDE
}
// HIDE_END
