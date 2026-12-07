use tixel_rs::geometry::{Geometry, Tixel, Vector3, offset};
use tixel_rs::units::{m, mm, s};
use tixel_rs_pattern::{
    LaguerreGaussianOption, laguerre_gaussian_intensity, laguerre_gaussian_phase, wavelength,
};

fn main() {
    let geometry = Geometry::new(vec![Tixel::default()]);

    let target = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm);
    let axis = Vector3::z_axis();
    let wavelength = wavelength(340.0 * m / s);
    let mut phases = geometry.phase_buffer();
    let mut intensities = geometry.intensity_buffer();

    // ANCHOR: api
    let option = LaguerreGaussianOption {
        p: 1,
        l: 1,
        waist: 10.0 * mm,
    };
    laguerre_gaussian_phase(&geometry, target, axis, option, wavelength, &mut phases);
    laguerre_gaussian_intensity(
        &geometry,
        target,
        axis,
        option,
        wavelength,
        &mut intensities,
    );
    // ANCHOR_END: api
}
