use tixel_firmware_protocol::params::ULTRASOUND_FREQ_HZ;
use tixel_rs_core::common::{Length, Velocity};

#[must_use]
pub fn wavelength(sound_speed: Velocity) -> Length {
    let freq = ULTRASOUND_FREQ_HZ as f32;
    Length::from_mm(sound_speed.mm_s() / freq)
}
