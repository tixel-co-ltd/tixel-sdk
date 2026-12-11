use alloc::vec::Vec;

use nalgebra::{Isometry3, Point3, Translation3, UnitQuaternion};
use tixel_protocol::{
    LANES_PER_UNIT, NUM_BLOCKS_PER_LANE, TRANSDUCERS_PER_BLOCK, TRANSDUCERS_PER_LANE,
};

use super::device::Device;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tixel {
    pub origin: Point3<f32>,
    pub rotation: UnitQuaternion<f32>,
}

impl Tixel {
    #[doc(hidden)]
    pub const LANES: usize = LANES_PER_UNIT;
    #[doc(hidden)]
    pub const BLOCKS_PER_LANE: usize = NUM_BLOCKS_PER_LANE;
    #[doc(hidden)]
    pub const TRANSDUCERS_PER_BLOCK: usize = TRANSDUCERS_PER_BLOCK;
    #[doc(hidden)]
    pub const TRANSDUCERS_PER_LANE: usize = TRANSDUCERS_PER_LANE;

    pub const GRID_X: usize = 20;
    pub const GRID_Y: usize = 14;
    pub const NUM_TRANSDUCERS: usize = Self::GRID_X * Self::GRID_Y;

    pub const PITCH_MM: f32 = 10.5;
    pub const DEVICE_WIDTH: f32 = Self::GRID_X as f32 * Self::PITCH_MM;
    pub const DEVICE_HEIGHT: f32 = Self::GRID_Y as f32 * Self::PITCH_MM;

    #[must_use]
    pub const fn new(origin: Point3<f32>, rotation: UnitQuaternion<f32>) -> Self {
        Self { origin, rotation }
    }

    #[rustfmt::skip]
    const WIRE_INDEX: [u16; Self::NUM_TRANSDUCERS] = [
         34,  33,  32,  31,  30,  41,  40,  39,  38,  37, 238, 239, 240, 241, 242, 245, 246, 247, 248, 249,
         29,  28,  27,  26,  25,  36,  35,  42,  43,  44, 243, 244, 237, 236, 235, 250, 251, 252, 253, 254,
         24,  23,  22,  21,  20,  45,  46,  47,  48,  49, 234, 233, 232, 231, 230, 255, 256, 257, 258, 259,
         19,  18,  17,  16,  15,  50,  51,  52,  53,  54, 229, 228, 227, 226, 225, 260, 261, 262, 263, 264,
         14,  13,  12,  11,  10,  55,  58,  57,  56,  59, 224, 223, 222, 221, 220, 265, 266, 267, 268, 269,
          9,   8,   7,   6,   5,  60,  61,  62,  63,  64, 219, 218, 217, 216, 215, 270, 271, 272, 273, 274,
          4,   3,   2,   1,   0,  65,  66,  67,  68,  69, 214, 213, 212, 211, 210, 275, 276, 277, 278, 279,
        139, 137, 138, 136, 135,  70,  71,  72,  73,  74, 209, 208, 207, 206, 205, 140, 141, 142, 143, 144,
        134, 133, 132, 131, 130,  75,  76,  77,  81,  80, 204, 202, 203, 201, 200, 145, 146, 147, 151, 150,
        129, 128, 127, 126, 125,  79,  78,  82,  83,  84, 199, 198, 197, 196, 193, 148, 149, 152, 153, 154,
        124, 123, 122, 121, 120,  85,  86,  87,  88,  89, 192, 191, 194, 195, 190, 155, 156, 157, 158, 159,
        119, 118, 117, 116, 115,  90,  91,  92,  93,  94, 189, 188, 187, 186, 185, 160, 161, 162, 163, 167,
        114, 113, 112, 111, 110,  95,  96,  97, 104, 103, 184, 183, 182, 181, 180, 166, 165, 164, 174, 173,
        109, 108, 107, 106, 105, 102, 101, 100,  99,  98, 179, 178, 177, 176, 175, 172, 171, 170, 169, 168,
    ];

    const GRID_INDEX: [u16; Self::NUM_TRANSDUCERS] = {
        let mut inverse = [0u16; Self::NUM_TRANSDUCERS];
        let mut idx = 0;
        while idx < Self::NUM_TRANSDUCERS {
            inverse[Self::WIRE_INDEX[idx] as usize] = idx as u16;
            idx += 1;
        }
        inverse
    };

    #[must_use]
    pub const fn wire_index(transducer_idx: usize) -> usize {
        Self::WIRE_INDEX[transducer_idx] as usize
    }

    #[must_use]
    pub const fn grid_index(wire_idx: usize) -> usize {
        Self::GRID_INDEX[wire_idx] as usize
    }
}

const _: () = assert!(Tixel::NUM_TRANSDUCERS == Tixel::LANES * Tixel::TRANSDUCERS_PER_LANE);

impl Default for Tixel {
    fn default() -> Self {
        Self {
            origin: Point3::origin(),
            rotation: UnitQuaternion::identity(),
        }
    }
}

impl From<Tixel> for Device {
    fn from(tixel: Tixel) -> Self {
        let isometry = Isometry3::from_parts(Translation3::from(tixel.origin), tixel.rotation);
        let positions: Vec<_> = (0..Tixel::GRID_Y)
            .flat_map(|y| {
                (0..Tixel::GRID_X).map(move |x| {
                    isometry
                        * Point3::new(x as f32 * Tixel::PITCH_MM, y as f32 * Tixel::PITCH_MM, 0.0)
                })
            })
            .collect();
        Device::new(tixel.rotation, positions)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_constants() {
        assert_eq!(Tixel::NUM_TRANSDUCERS, 280);
        assert_eq!(Tixel::GRID_X, 20);
        assert_eq!(Tixel::GRID_Y, 14);
        assert_eq!(Tixel::TRANSDUCERS_PER_LANE, 70);
    }

    #[test]
    fn wire_index_is_a_permutation() {
        let mut seen = [false; Tixel::NUM_TRANSDUCERS];
        for idx in 0..Tixel::NUM_TRANSDUCERS {
            let wire = Tixel::wire_index(idx);
            assert!(wire < Tixel::NUM_TRANSDUCERS);
            assert!(!seen[wire]);
            seen[wire] = true;
        }
    }

    #[test]
    fn grid_index_inverts_wire_index() {
        for idx in 0..Tixel::NUM_TRANSDUCERS {
            assert_eq!(Tixel::grid_index(Tixel::wire_index(idx)), idx);
        }
    }

    #[test]
    fn wire_index_matches_core_1a_wiring() {
        let at = |x: usize, y: usize| Tixel::wire_index(y * Tixel::GRID_X + x);
        assert_eq!(at(0, 0), 34);
        assert_eq!(at(Tixel::GRID_X - 1, 0), 249);
        assert_eq!(at(0, Tixel::GRID_Y - 1), 109);
        assert_eq!(at(Tixel::GRID_X - 1, Tixel::GRID_Y - 1), 168);
    }

    #[test]
    fn lanes_cover_2x2_quadrants() {
        for y in 0..Tixel::GRID_Y {
            for x in 0..Tixel::GRID_X {
                let lane = Tixel::wire_index(y * Tixel::GRID_X + x) / Tixel::TRANSDUCERS_PER_LANE;
                let expected = match (x < Tixel::GRID_X / 2, y < Tixel::GRID_Y / 2) {
                    (true, true) => 0,
                    (true, false) => 1,
                    (false, false) => 2,
                    (false, true) => 3,
                };
                assert_eq!(lane, expected, "x={x} y={y}");
            }
        }
    }

    #[test]
    fn device_positions_are_row_major_grid() {
        let dev: Device = Tixel::default().into();
        assert_eq!(dev.num_transducers(), Tixel::NUM_TRANSDUCERS);
        assert_eq!(dev.position(0), Point3::new(0.0, 0.0, 0.0));
        assert_eq!(dev.position(1), Point3::new(10.5, 0.0, 0.0));
        assert_eq!(dev.position(Tixel::GRID_X), Point3::new(0.0, 10.5, 0.0));
        assert_eq!(
            dev.position(Tixel::NUM_TRANSDUCERS - 1),
            Point3::new(199.5, 136.5, 0.0)
        );
    }

    #[test]
    fn translated_device_offsets_positions() {
        let dev: Device =
            Tixel::new(Point3::new(200.0, 0.0, 0.0), UnitQuaternion::identity()).into();
        assert_eq!(dev.position(0), Point3::new(200.0, 0.0, 0.0));
    }
}
