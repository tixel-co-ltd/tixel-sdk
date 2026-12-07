use anyhow::Result;

use tixel_rs::units::Hz;
use tixel_rs::value::SamplingConfig;
use tixel_rs_modulation::{SquareOption, modulation_buffer, square};

fn main() -> Result<()> {
    let freq = 150 * Hz;
    let low = u8::MIN;
    let high = u8::MAX;
    let duty = 0.5;
    let option =
        // ANCHOR: option
        SquareOption {
            low,
            high,
            duty,
        }
        // ANCHOR_END: option
        ;
    let config = SamplingConfig::FREQ_4K;
    let mut dst = modulation_buffer();
    // ANCHOR: api
    square(freq, &option, config, &mut dst)?;
    // ANCHOR_END: api
    Ok(())
}
