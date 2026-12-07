use std::f64::consts::PI;
use std::sync::LazyLock;

use tixel_protocol::{
    Emission, FocusWord, Intensity, PWE_TABLE_SIZE, Phase, TRANSDUCERS_PER_DEVICE,
};

const PERIOD: f64 = 256.0;
const ATAN_AXIS: usize = 128;

pub static PWE_TABLE_DEFAULT: LazyLock<[u8; PWE_TABLE_SIZE]> = LazyLock::new(|| {
    core::array::from_fn(|i| ((i as f64 / 255.0).asin() / PI * PERIOD).round() as u8)
});

static SIN_TABLE: LazyLock<[u8; 256]> = LazyLock::new(|| {
    core::array::from_fn(|q| (127.5 * (1.0 + (2.0 * PI * q as f64 / PERIOD).sin())).round() as u8)
});

static ATAN_TABLE: LazyLock<Vec<u8>> = LazyLock::new(|| {
    (0..ATAN_AXIS * ATAN_AXIS)
        .map(|i| {
            let y = (i / ATAN_AXIS) as f64 - 64.0;
            let x = (i % ATAN_AXIS) as f64 - 64.0;
            ((-y.atan2(x) / (2.0 * PI) * PERIOD).round() as i32).rem_euclid(256) as u8
        })
        .collect()
});

#[must_use]
pub const fn mul_255(a: u8, b: u8) -> u8 {
    ((a as u32 * b as u32) / 255) as u8
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Position {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl From<FocusWord> for Position {
    fn from(word: FocusWord) -> Self {
        Self {
            x: word.x(),
            y: word.y(),
            z: word.z(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FociConfig {
    pub num_foci: u8,
    pub coord_shift: u8,
    pub sound_speed: u16,
}

#[must_use]
pub fn expand_foci(
    positions: &[Position; TRANSDUCERS_PER_DEVICE],
    config: FociConfig,
    foci: &[u8],
) -> [Emission; TRANSDUCERS_PER_DEVICE] {
    let num_foci = usize::from(config.num_foci);
    let shift = u32::from(config.coord_shift);
    let foci: Vec<(Position, u32)> = foci
        .as_chunks::<{ size_of::<FocusWord>() }>()
        .0
        .iter()
        .take(num_foci)
        .map(|bytes| {
            let word = FocusWord::read(bytes);
            (Position::from(word), u32::from(word.trailer()))
        })
        .collect();
    let intensity = Intensity(foci[0].1 as u8);
    positions.map(|transducer| {
        let (mut sin_acc, mut cos_acc) = (0u32, 0u32);
        for (k, (focus, trailer)) in foci.iter().enumerate() {
            let dx = (focus.x - transducer.x) >> shift;
            let dy = (focus.y - transducer.y) >> shift;
            let dz = (focus.z - transducer.z) >> shift;
            let square = |v: i32| v.wrapping_mul(v) as u32;
            let d2 = square(dx).wrapping_add(square(dy)).wrapping_add(square(dz));
            let offset = if k == 0 { 0 } else { *trailer };
            let q = ((d2.isqrt() << (14 + shift)) / u32::from(config.sound_speed))
                .wrapping_add(offset) as usize;
            sin_acc += u32::from(SIN_TABLE[q % 256]);
            cos_acc += u32::from(SIN_TABLE[(q + 64) % 256]);
        }
        let sin = (sin_acc / num_foci as u32) >> 1;
        let cos = (cos_acc / num_foci as u32) >> 1;
        Emission {
            phase: Phase(ATAN_TABLE[((sin << 7) | cos) as usize]),
            intensity,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pulse_width_table_is_the_inverse_sine() {
        assert_eq!(PWE_TABLE_DEFAULT[0], 0);
        assert_eq!(PWE_TABLE_DEFAULT[255], 128);
        assert!(PWE_TABLE_DEFAULT.windows(2).all(|w| w[0] <= w[1]));
    }

    #[test]
    fn mul_255_is_the_floor_of_the_normalised_product() {
        assert_eq!(mul_255(255, 255), 255);
        assert_eq!(mul_255(255, 0), 0);
        assert_eq!(mul_255(128, 255), 128);
        assert_eq!(mul_255(254, 128), 127);
    }

    #[test]
    fn a_focus_one_wavelength_away_lands_on_phase_zero() {
        let sound_speed = 340 * 64;
        let wavelength_units = (340.0 / 40_000.0 / 0.000_025f64).round() as i32;
        let positions = [Position::default(); TRANSDUCERS_PER_DEVICE];
        let focus = FocusWord::new().with_z(wavelength_units).with_trailer(255);
        let out = expand_foci(
            &positions,
            FociConfig {
                num_foci: 1,
                coord_shift: 0,
                sound_speed,
            },
            &focus.to_le_bytes(),
        );
        assert!(out.iter().all(|e| e.intensity == Intensity(255)));
        assert!(out.iter().all(|e| e.phase.0 <= 1 || e.phase.0 >= 255));
    }
}
