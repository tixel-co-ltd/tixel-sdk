use tixel_rs::units::Hz;
use tixel_rs::value::SamplingConfig;
use tixel_rs_modulation::{SineOption, modulation_buffer, radiation_pressure, sine};

// HIDE
fn main() -> anyhow::Result<()> {
    // HIDE_END
    let mut buffer = modulation_buffer();
    sine(
        150 * Hz,
        &SineOption::default(),
        SamplingConfig::FREQ_4K,
        &mut buffer,
    )?;

    radiation_pressure(&mut buffer);

    // HIDE
    Ok(())
}
// HIDE_END
