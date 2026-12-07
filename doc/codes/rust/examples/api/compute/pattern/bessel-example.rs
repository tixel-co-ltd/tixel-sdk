use tixel_rs::geometry::{Geometry, Tixel, Vector3, offset};
use tixel_rs::units::{deg, m, mm, s};
use tixel_rs_pattern::{BesselOption, bessel, wavelength};

// HIDE
fn main() {
    // HIDE_END
    let geometry = Geometry::new(vec![Tixel::default()]);

    let mut emissions = geometry.pattern_buffer();

    bessel(
        &geometry,
        geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm),
        Vector3::z_axis(),
        18.0 * deg,
        wavelength(340.0 * m / s),
        &BesselOption::default(),
        &mut emissions,
    );
    // HIDE
}
// HIDE_END
