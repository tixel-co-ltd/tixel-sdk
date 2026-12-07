use tixel_rs::geometry::{Geometry, Tixel, Vector3, offset};
use tixel_rs::units::{m, mm, s};
use tixel_rs_pattern::{
    LaguerreGaussianOption, laguerre_gaussian_intensity, laguerre_gaussian_phase, wavelength,
};

// HIDE
fn main() {
    // HIDE_END
    let geometry = Geometry::new(vec![Tixel::default()]);

    let mut phases = geometry.phase_buffer();
    let mut intensities = geometry.intensity_buffer();

    let target = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm);
    let option = LaguerreGaussianOption {
        p: 0,
        l: 1,
        waist: 10.0 * mm,
    };
    let wavelength = wavelength(340.0 * m / s);
    laguerre_gaussian_phase(
        &geometry,
        target,
        Vector3::z_axis(),
        option,
        wavelength,
        &mut phases,
    );
    laguerre_gaussian_intensity(
        &geometry,
        target,
        Vector3::z_axis(),
        option,
        wavelength,
        &mut intensities,
    );
    // HIDE
}
// HIDE_END
