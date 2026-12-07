use tixel_rs::geometry::{Geometry, Tixel, Vector3, offset};
use tixel_rs::units::{deg, m, mm, s};
use tixel_rs::value::{Intensity, Phase};
use tixel_rs_pattern::{BesselOption, bessel, wavelength};

fn main() {
    let geometry = Geometry::new(vec![Tixel::default()]);

    let apex = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm);
    let direction = Vector3::z_axis();
    let theta = 18.0 * deg;
    let wavelength = wavelength(340.0 * m / s);
    let intensity = Intensity::MAX;
    let phase_offset = Phase::ZERO;
    let option =
        // ANCHOR: option
        BesselOption {
            intensity,
            phase_offset,
        }
        // ANCHOR_END: option
        ;
    let mut dst = geometry.pattern_buffer();

    // ANCHOR: api
    bessel(
        &geometry, apex, direction, theta, wavelength, &option, &mut dst,
    );
    // ANCHOR_END: api
}
