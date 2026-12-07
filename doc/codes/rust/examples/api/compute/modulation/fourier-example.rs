use tixel_rs::units::Hz;
use tixel_rs::value::SamplingConfig;
use tixel_rs_modulation::{FourierOption, SineComponent, SineOption, fourier, modulation_buffer};

// HIDE
fn main() -> anyhow::Result<()> {
    // HIDE_END
    let mut dst = modulation_buffer();

    fourier(
        &[
            SineComponent {
                freq: 100 * Hz,
                option: SineOption::default(),
            },
            SineComponent {
                freq: 150 * Hz,
                option: SineOption::default(),
            },
        ],
        &FourierOption {
            scale_factor: None,
            clamp: false,
            offset: 0x00,
        },
        SamplingConfig::FREQ_4K,
        &mut dst,
    )?;

    // HIDE
    Ok(())
}
// HIDE_END
