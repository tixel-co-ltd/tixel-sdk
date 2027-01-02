#![allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]

use crate::error::ModulationError;

pub(crate) fn quantize(
    samples: impl ExactSizeIterator<Item = f32>,
    clamp: bool,
    dst: &mut Vec<u8>,
) -> Result<(), ModulationError> {
    dst.clear();
    dst.reserve(samples.len());
    let mut nan = false;
    let mut out_of_range = false;
    dst.extend(samples.map(|v| {
        if v.is_nan() {
            nan = true;
            return 0;
        }
        let v = v.floor() as i32;
        if (0..=255).contains(&v) {
            v as u8
        } else if clamp {
            v.clamp(0, 255) as u8
        } else {
            out_of_range = true;
            0
        }
    }));
    if nan {
        Err(ModulationError::ValueNaN)
    } else if out_of_range {
        Err(ModulationError::ValueOutOfRange)
    } else {
        Ok(())
    }
}
