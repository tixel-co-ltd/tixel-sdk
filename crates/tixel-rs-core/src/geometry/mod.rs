mod device;
mod mask;
mod tixel;

pub use device::Device;
pub use mask::{TransducerMask, TransducerMaskError};
pub use nalgebra::{Point3, Quaternion, UnitQuaternion, UnitVector3, Vector3};
pub use tixel::Tixel;

use alloc::{vec, vec::Vec};

use crate::common::Length;
use crate::value::{Intensity, Phase};

#[must_use]
pub fn point(x: Length, y: Length, z: Length) -> Point3<f32> {
    Point3::new(x.mm(), y.mm(), z.mm())
}

#[must_use]
pub fn offset(x: Length, y: Length, z: Length) -> Vector3<f32> {
    Vector3::new(x.mm(), y.mm(), z.mm())
}

#[derive(Clone, Debug)]
pub struct Geometry {
    devices: Vec<Device>,
}

impl Geometry {
    #[must_use]
    pub fn new<D: Into<Device>>(devices: impl IntoIterator<Item = D>) -> Self {
        Self {
            devices: devices
                .into_iter()
                .enumerate()
                .map(|(i, d)| {
                    let mut device = d.into();
                    device.set_idx(i);
                    device
                })
                .collect(),
        }
    }

    #[must_use]
    pub const fn num_devices(&self) -> usize {
        self.devices.len()
    }

    #[must_use]
    pub fn num_transducers(&self) -> usize {
        self.devices.iter().map(Device::num_transducers).sum()
    }

    fn buffer_filled_with<T: Clone>(&self, value: T) -> Vec<Vec<T>> {
        self.devices
            .iter()
            .map(|d| vec![value.clone(); d.num_transducers()])
            .collect()
    }

    #[must_use]
    pub fn phase_buffer(&self) -> Vec<Vec<Phase>> {
        self.buffer_filled_with(Phase::ZERO)
    }

    #[must_use]
    pub fn intensity_buffer(&self) -> Vec<Vec<Intensity>> {
        self.buffer_filled_with(Intensity::MAX)
    }

    #[must_use]
    pub fn output_mask_buffer(&self) -> Vec<Vec<u8>> {
        self.buffer_filled_with(tixel_protocol::OUTPUT_MASK_UNITY)
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.devices.is_empty()
    }

    pub fn iter(&self) -> core::slice::Iter<'_, Device> {
        self.devices.iter()
    }

    #[must_use]
    pub fn center(&self) -> Point3<f32> {
        let n = self.devices.len() as f32;
        let sum = self
            .devices
            .iter()
            .fold(Vector3::zeros(), |acc, d| acc + d.center().coords);
        Point3::from(sum / n)
    }
}

impl core::ops::Index<usize> for Geometry {
    type Output = Device;

    fn index(&self, index: usize) -> &Device {
        &self.devices[index]
    }
}

impl<'a> IntoIterator for &'a Geometry {
    type Item = &'a Device;
    type IntoIter = core::slice::Iter<'a, Device>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geometry_sets_device_idx_and_num_transducers() {
        let g = Geometry::new(vec![Tixel::default(), Tixel::default()]);
        assert_eq!(g[0].idx(), 0);
        assert_eq!(g[1].idx(), 1);
        assert_eq!(g.num_transducers(), 2 * Tixel::NUM_TRANSDUCERS);
    }

    #[test]
    fn phase_and_intensity_buffers_match_layout() {
        let g = Geometry::new(vec![Tixel::default()]);
        let phases = g.phase_buffer();
        let intensities = g.intensity_buffer();
        assert_eq!(phases.len(), 1);
        assert_eq!(phases[0].len(), Tixel::NUM_TRANSDUCERS);
        assert!(phases[0].iter().all(|&p| p == Phase::ZERO));
        assert_eq!(intensities.len(), 1);
        assert_eq!(intensities[0].len(), Tixel::NUM_TRANSDUCERS);
        assert!(intensities[0].iter().all(|&i| i == Intensity::MAX));
    }

    #[test]
    fn point_and_offset_are_mm() {
        use crate::common::units::{m, mm};
        assert_eq!(
            point(1.0 * m, 2.0 * mm, 0.0 * mm),
            Point3::new(1000.0, 2.0, 0.0)
        );
        assert_eq!(
            offset(0.0 * mm, 0.0 * mm, 150.0 * mm),
            Vector3::new(0.0, 0.0, 150.0)
        );
    }
}
