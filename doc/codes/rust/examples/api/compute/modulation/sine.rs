use anyhow::Result;

use tixel_rs::units::{Hz, rad};
use tixel_rs::value::SamplingConfig;
use tixel_rs_modulation::{SineOption, modulation_buffer, sine};

fn main() -> Result<()> {
    let freq = 150 * Hz;
    let amplitude = 0xFF;
    let offset = 0x80;
    let phase = 0.0 * rad;
    let clamp = false;
    let option =
        // ANCHOR: option
        SineOption {
            amplitude,
            offset,
            phase,
            clamp,
        }
        // ANCHOR_END: option
        ;
    let config = SamplingConfig::FREQ_4K;
    let mut dst = modulation_buffer();
    // ANCHOR: api
    sine(freq, &option, config, &mut dst)?;
    // ANCHOR_END: api
    Ok(())
}
