#![allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]

pub fn radiation_pressure(samples: &mut [u8]) {
    for v in samples.iter_mut() {
        *v = ((f32::from(*v) / 255.0).sqrt() * 255.0).round() as u8;
    }
}
