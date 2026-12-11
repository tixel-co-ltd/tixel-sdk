#![cfg_attr(not(test), no_std)]

extern crate alloc;

pub mod common;
pub mod geometry;
pub mod params;
#[doc(hidden)]
pub mod protocol;
pub mod value;

pub use nalgebra;

pub use common::units;
pub use common::{Angle, Freq, Length, Velocity};
pub use geometry::{
    Device, Geometry, Point3, Quaternion, Tixel, TransducerMask, TransducerMaskError,
    UnitQuaternion, UnitVector3, Vector3, offset, point,
};
pub use protocol::FirmwareVersion;

#[cfg(test)]
#[macro_export]
macro_rules! assert_close {
    ($a:expr, $b:expr) => {{
        let (a, b): (f32, f32) = ($a, $b);
        assert!((a - b).abs() <= 1e-4 * b.abs().max(1.0), "{a} != {b}");
    }};
}
