use tixel_rs::geometry::{Geometry, Tixel, Vector3};
use tixel_rs::units::{m, s};
use tixel_rs_pattern::{plane, wavelength};

fn main() {
    let geometry = Geometry::new(vec![Tixel::default()]);

    let direction = Vector3::z_axis();
    let wavelength = wavelength(340.0 * m / s);
    let mut phases = geometry.phase_buffer();

    // ANCHOR: api
    plane(&geometry, direction, wavelength, &mut phases);
    // ANCHOR_END: api
}
