use core::f32::consts::PI;

use nalgebra::Complex;

use tixel_rs_core::common::Length;
use tixel_rs_core::common::units::rad;
use tixel_rs_core::geometry::{Geometry, Point3, UnitVector3};
use tixel_rs_core::value::Phase;

use crate::amplitude_target::AmplitudeTarget;
use crate::directivity::Directivity;
use crate::error::HoloError;

const NOMINAL_PRESSURE_PA: f32 = 20.0;
const NOMINAL_DISTANCE_MM: f32 = 300.0;
const NOMINAL_DRIVE_VRMS: f32 = 10.0;
const DRIVE_VPP: f32 = 18.0;
const DRIVE_FUNDAMENTAL_VRMS: f32 = DRIVE_VPP * core::f32::consts::SQRT_2 / PI;
pub const P0: f32 =
    NOMINAL_PRESSURE_PA * NOMINAL_DISTANCE_MM * DRIVE_FUNDAMENTAL_VRMS / NOMINAL_DRIVE_VRMS;

#[must_use]
pub(crate) fn propagate(
    tr_pos: Point3<f32>,
    tr_dir: UnitVector3<f32>,
    target: Point3<f32>,
    wavenumber: f32,
    directivity: Directivity,
) -> Complex<f32> {
    let diff = target - tr_pos;
    let dist = diff.norm();
    let r = P0 / dist * directivity.value_at(tr_dir, &diff);
    let (sin, cos) = (wavenumber * dist).sin_cos();
    Complex::new(r * cos, r * sin)
}

pub(crate) fn wavenumber(wavelength: Length) -> f32 {
    2.0 * PI / wavelength.mm()
}

pub(crate) fn reject_focus_on_transducer(
    foci: &[AmplitudeTarget],
    device: usize,
    transducer: usize,
    pos: Point3<f32>,
) -> Result<(), HoloError> {
    match foci.iter().position(|f| (f.point - pos).norm() == 0.0) {
        Some(focus) => Err(HoloError::FocusOnTransducer {
            focus,
            device,
            transducer,
        }),
        None => Ok(()),
    }
}

pub(crate) fn validate_dst_len<T>(dst: &[Vec<T>], geometry: &Geometry) -> Result<(), HoloError> {
    if dst.len() != geometry.num_devices() {
        return Err(HoloError::DstDeviceCountMismatch {
            got: dst.len(),
            expected: geometry.num_devices(),
        });
    }
    for (device, (slot, dev)) in dst.iter().zip(geometry.iter()).enumerate() {
        if slot.len() != dev.num_transducers() {
            return Err(HoloError::DstTransducerCountMismatch {
                device,
                got: slot.len(),
                expected: dev.num_transducers(),
            });
        }
    }
    Ok(())
}

pub(crate) fn phase_of(v: Complex<f32>) -> Phase {
    Phase::from(nalgebra::ComplexField::argument(v) * rad)
}
