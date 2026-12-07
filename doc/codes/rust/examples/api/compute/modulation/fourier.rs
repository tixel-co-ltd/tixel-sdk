use anyhow::Result;

use tixel_rs::units::Hz;
use tixel_rs::value::SamplingConfig;
use tixel_rs_modulation::{FourierOption, SineComponent, SineOption, fourier, modulation_buffer};

fn main() -> Result<()> {
    let scale_factor = None;
    let clamp = false;
    let offset = 0x00;
    let option =
        // ANCHOR: option
        FourierOption {
            scale_factor,
            clamp,
            offset,
        }
        // ANCHOR_END: option
        ;
    let mut dst = modulation_buffer();

    // ANCHOR: components
    SineComponent {
        freq: 100 * Hz,
        option: SineOption::default(),
    };
    // ANCHOR_END: components

    let components = [
        SineComponent {
            freq: 100 * Hz,
            option: SineOption::default(),
        },
        SineComponent {
            freq: 150 * Hz,
            option: SineOption::default(),
        },
    ];
    let config = SamplingConfig::FREQ_4K;
    // ANCHOR: api
    fourier(&components, &option, config, &mut dst)?;
    // ANCHOR_END: api
    Ok(())
}
