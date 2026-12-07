use std::num::NonZeroU8;

use rand::seq::SliceRandom;

use tixel_rs::geometry::{Geometry, Tixel, offset};
use tixel_rs::units::{m, mm, s};
use tixel_rs::value::{Emission, Intensity};
use tixel_rs_pattern::wavelength;
use tixel_rs_pattern_holo::{
    AmplitudeTarget, Directivity, GreedyOption, Pa, abs_objective_func, greedy,
};

// HIDE
fn main() -> anyhow::Result<()> {
    // HIDE_END
    let geometry = Geometry::new(vec![Tixel::default()]);

    let mut order: Vec<usize> = (0..geometry.num_transducers()).collect();
    order.shuffle(&mut rand::rng());

    let mut emissions = geometry.pattern_buffer();
    for slot in &mut emissions {
        slot.fill(Emission {
            intensity: Intensity::MAX,
            ..Default::default()
        });
    }

    greedy(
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
        &order,
        &GreedyOption {
            phase_quantization_levels: NonZeroU8::new(16).unwrap(),
            directivity: Directivity::Sphere,
            objective_func: abs_objective_func,
        },
        &mut emissions,
    )?;

    // HIDE
    Ok(())
}
// HIDE_END
