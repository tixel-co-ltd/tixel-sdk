use std::num::NonZeroU16;
use std::time::Duration;

use anyhow::Result;

use tixel_rs::units::kHz;
use tixel_rs::value::SamplingConfig;

fn main() -> Result<()> {
    // ANCHOR: api
    SamplingConfig::new(NonZeroU16::new(10).unwrap());
    SamplingConfig::from_freq(4. * kHz)?;
    SamplingConfig::from_period(Duration::from_micros(250))?;
    SamplingConfig::FREQ_4K;
    // ANCHOR_END: api

    // ANCHOR: query
    let config = SamplingConfig::FREQ_4K;
    let divide = config.divide();
    let freq = config.freq();
    let period = config.period();
    // ANCHOR_END: query

    let _ = (divide, freq, period);
    Ok(())
}
