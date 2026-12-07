use tixel_rs::geometry::{Geometry, Tixel, offset};
use tixel_rs::units::{m, mm, s};
use tixel_rs::value::{Intensity, Phase};
use tixel_rs_pattern::{FocusOption, focus, wavelength};

fn main() {
    let geometry = Geometry::new(vec![Tixel::default()]);

    let target = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm);
    let wavelength = wavelength(340.0 * m / s);
    let intensity = Intensity::MAX;
    let phase_offset = Phase::ZERO;
    let option =
        // ANCHOR: option
        FocusOption {
            intensity,
            phase_offset,
        }
        // ANCHOR_END: option
        ;
    let mut dst = geometry.pattern_buffer();

    // ANCHOR: api
    focus(&geometry, target, wavelength, &option, &mut dst);
    // ANCHOR_END: api
}
