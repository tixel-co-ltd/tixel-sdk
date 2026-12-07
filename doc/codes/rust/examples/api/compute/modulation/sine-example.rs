use tixel_rs::units::{Hz, rad};
use tixel_rs::value::SamplingConfig;
use tixel_rs_modulation::{SineOption, modulation_buffer, sine};

// HIDE
fn main() -> anyhow::Result<()> {
    // HIDE_END
    let mut dst = modulation_buffer();

    sine(
        150 * Hz,
        &SineOption {
            amplitude: 0xFF,
            offset: 0x80,
            phase: 0.0 * rad,
            clamp: false,
        },
        SamplingConfig::FREQ_4K,
        &mut dst,
    )?;

    // HIDE
    Ok(())
}
// HIDE_END
