use std::num::NonZeroUsize;

use tixel_rs::geometry::{Geometry, Tixel, TransducerMask, offset};
use tixel_rs::units::{m, mm, s};
use tixel_rs::value::Intensity;
use tixel_rs_pattern::wavelength;
use tixel_rs_pattern_holo::{
    AmplitudeTarget, Directivity, GspatOption, IntensityConstraint, NalgebraBackend, Pa, gspat,
};

// HIDE
fn main() -> anyhow::Result<()> {
    // HIDE_END
    let geometry = Geometry::new(vec![Tixel::default()]);

    let mut phases = geometry.phase_buffer();
    let mut intensities = geometry.intensity_buffer();

    gspat(
        &NalgebraBackend,
        &geometry,
        &[
            AmplitudeTarget {
                point: geometry.center() + offset(-30.0 * mm, 0.0 * mm, 150.0 * mm),
                amplitude: 2.5e3 * Pa,
            },
            AmplitudeTarget {
                point: geometry.center() + offset(30.0 * mm, 0.0 * mm, 150.0 * mm),
                amplitude: 2.5e3 * Pa,
            },
        ],
        wavelength(340.0 * m / s),
        &GspatOption {
            repeat: NonZeroUsize::new(100).unwrap(),
            constraint: IntensityConstraint::Clamp(Intensity::MIN, Intensity::MAX),
            directivity: Directivity::Sphere,
            mask: TransducerMask::AllEnabled,
        },
        &mut phases,
        &mut intensities,
    )?;

    // HIDE
    Ok(())
}
// HIDE_END
