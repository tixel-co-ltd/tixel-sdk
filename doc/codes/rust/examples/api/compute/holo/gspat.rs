use std::num::NonZeroUsize;

use tixel_rs::geometry::{Geometry, Tixel, TransducerMask, offset};
use tixel_rs::units::{m, mm, s};
use tixel_rs::value::Intensity;
use tixel_rs_pattern::wavelength;
use tixel_rs_pattern_holo::{
    AmplitudeTarget, Directivity, GspatOption, IntensityConstraint, NalgebraBackend, Pa, gspat,
};

fn main() -> anyhow::Result<()> {
    let geometry = Geometry::new(vec![Tixel::default()]);

    let center = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm);
    let foci = [
        AmplitudeTarget {
            point: center + offset(-30.0 * mm, 0.0 * mm, 0.0 * mm),
            amplitude: 2.5e3 * Pa,
        },
        AmplitudeTarget {
            point: center + offset(30.0 * mm, 0.0 * mm, 0.0 * mm),
            amplitude: 2.5e3 * Pa,
        },
    ];

    let wavelength = wavelength(340.0 * m / s);
    let repeat = NonZeroUsize::new(100).unwrap();
    let constraint = IntensityConstraint::Clamp(Intensity::MIN, Intensity::MAX);
    let directivity = Directivity::Sphere;
    let mask = TransducerMask::AllEnabled;
    let option =
        // ANCHOR: option
        GspatOption {
            repeat,
            constraint,
            directivity,
            mask,
        }
        // ANCHOR_END: option
        ;
    let mut phases = geometry.phase_buffer();
    let mut intensities = geometry.intensity_buffer();
    // ANCHOR: api
    gspat(
        &NalgebraBackend,
        &geometry,
        &foci,
        wavelength,
        &option,
        &mut phases,
        &mut intensities,
    )?;
    // ANCHOR_END: api
    Ok(())
}
