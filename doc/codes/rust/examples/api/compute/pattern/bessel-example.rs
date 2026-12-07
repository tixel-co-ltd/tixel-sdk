use tixel_rs::geometry::{Geometry, Tixel, Vector3, offset};
use tixel_rs::units::{deg, m, mm, s};
use tixel_rs_pattern::{bessel, wavelength};

// HIDE
fn main() {
    // HIDE_END
    let geometry = Geometry::new(vec![Tixel::default()]);

    let mut phases = geometry.phase_buffer();

    bessel(
        &geometry,
        geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm),
        Vector3::z_axis(),
        18.0 * deg,
        wavelength(340.0 * m / s),
        &mut phases,
    );
    // HIDE
}
// HIDE_END
