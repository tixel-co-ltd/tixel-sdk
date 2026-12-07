use tixel_rs::geometry::{Geometry, Tixel, Vector3};
use tixel_rs::units::{m, s};
use tixel_rs::value::{Intensity, Phase};
use tixel_rs_pattern::{PlaneOption, plane, wavelength};

fn main() {
    let geometry = Geometry::new(vec![Tixel::default()]);

    let direction = Vector3::z_axis();
    let wavelength = wavelength(340.0 * m / s);
    let intensity = Intensity::MAX;
    let phase_offset = Phase::ZERO;
    let option =
        // ANCHOR: option
        PlaneOption {
            intensity,
            phase_offset,
        }
        // ANCHOR_END: option
        ;
    let mut dst = geometry.pattern_buffer();

    // ANCHOR: api
    plane(&geometry, direction, wavelength, &option, &mut dst);
    // ANCHOR_END: api
}
