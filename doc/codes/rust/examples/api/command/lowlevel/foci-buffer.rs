use std::f32::consts::PI;

use tixel_rs::commands::{ConfigFociPattern, WriteFociBuffer};
use tixel_rs::geometry::{Point3, offset};
use tixel_rs::units::{m, mm, s};
use tixel_rs::value::{ControlPoints, PatternBank};

fn main() {
    let bank = PatternBank::B0;
    let buffer: Vec<ControlPoints> = (0..200)
        .map(|i| {
            let theta = 2.0 * PI * i as f32 / 200.0;
            ControlPoints::from(
                Point3::origin()
                    + offset(30.0 * mm * theta.cos(), 30.0 * mm * theta.sin(), 0.0 * mm),
            )
        })
        .collect();

    let start_index = 0;
    let points = &buffer;
    // ANCHOR: write
    WriteFociBuffer {
        bank,
        start_index,
        points,
    };
    // ANCHOR_END: write
    let num_foci = 1;
    let coord_shift = 0;
    let sound_speed = 340.0 * m / s;
    // ANCHOR: config
    ConfigFociPattern {
        num_foci,
        coord_shift,
        sound_speed,
    };
    // ANCHOR_END: config
}
