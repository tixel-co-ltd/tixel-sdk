use tixel_rs::units::Hz;
use tixel_rs::value::SamplingConfig;
use tixel_rs_modulation::{SquareOption, modulation_buffer, square};

// HIDE
fn main() -> anyhow::Result<()> {
    // HIDE_END
    let mut dst = modulation_buffer();

    square(
        150 * Hz,
        &SquareOption {
            low: u8::MIN,
            high: u8::MAX,
            duty: 0.5,
        },
        SamplingConfig::FREQ_4K,
        &mut dst,
    )?;

    // HIDE
    Ok(())
}
// HIDE_END
