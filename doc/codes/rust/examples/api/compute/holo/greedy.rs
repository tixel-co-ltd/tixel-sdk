use std::num::NonZeroU8;

use rand::seq::SliceRandom;

use tixel_rs::geometry::{Geometry, Tixel, offset};
use tixel_rs::units::{m, mm, s};
use tixel_rs::value::{Emission, Intensity};
use tixel_rs_pattern::wavelength;
use tixel_rs_pattern_holo::{
    AmplitudeTarget, Directivity, GreedyOption, Pa, abs_objective_func, greedy,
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
    let phase_quantization_levels = NonZeroU8::new(16).unwrap();
    let directivity = Directivity::Sphere;
    let objective_func = abs_objective_func;
    let option =
        // ANCHOR: option
        GreedyOption {
            phase_quantization_levels,
            directivity,
            objective_func,
        }
        // ANCHOR_END: option
        ;
    let mut order: Vec<usize> = (0..geometry.num_transducers()).collect();
    order.shuffle(&mut rand::rng());
    let mut dst = geometry.pattern_buffer();
    for slot in &mut dst {
        slot.fill(Emission {
            intensity: Intensity::MAX,
            ..Default::default()
        });
    }
    // ANCHOR: api
    greedy(&geometry, &foci, wavelength, &order, &option, &mut dst)?;
    // ANCHOR_END: api
    Ok(())
}
