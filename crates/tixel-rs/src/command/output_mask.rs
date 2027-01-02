use std::vec::Vec;

use tixel_firmware_protocol::array::instruction::{self};
use tixel_rs_core::geometry::Geometry;

use super::payload::{check_shape, impl_command, lanes, per_device};
use crate::controller::Payload;
use crate::error::PayloadError;

#[derive(Clone, Copy, Debug)]
pub struct WriteOutputMask<'a> {
    pub enabled: &'a [Vec<bool>],
}

impl WriteOutputMask<'_> {
    fn frames(&self, geometry: &Geometry) -> Result<Vec<Payload>, PayloadError> {
        check_shape(self.enabled, geometry)?;
        Ok(vec![per_device(geometry, |device| {
            lanes(|transducer| self.enabled[device][transducer]).map(|lane| {
                instruction::WriteOutputMask(lane.map(|block| {
                    block
                        .iter()
                        .enumerate()
                        .fold(0, |mask, (pin, &on)| mask | u16::from(on) << pin)
                        .into()
                }))
            })
        })])
    }
}

impl_command!(WriteOutputMask<'_>,);
