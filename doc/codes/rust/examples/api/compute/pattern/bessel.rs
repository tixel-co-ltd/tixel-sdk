use tixel_rs::geometry::{Geometry, Tixel, Vector3, offset};
use tixel_rs::units::{deg, m, mm, s};
use tixel_rs_pattern::{bessel, wavelength};

fn main() {
    let geometry = Geometry::new(vec![Tixel::default()]);

    let apex = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm);
    let direction = Vector3::z_axis();
    let theta = 18.0 * deg;
    let wavelength = wavelength(340.0 * m / s);
    let mut phases = geometry.phase_buffer();

    // ANCHOR: api
    bessel(&geometry, apex, direction, theta, wavelength, &mut phases);
    // ANCHOR_END: api
}
