use std::vec::Vec;

use tixel_firmware_protocol::{
    array::instruction::{self},
    params::PWE_TABLE_SIZE,
};
use tixel_rs_core::{geometry::Geometry, value::PulseWidth};

use super::payload::{broadcast, impl_command};
use crate::controller::Payload;
use crate::error::PayloadError;

#[derive(Clone, Copy, Debug)]
pub struct WritePulseWidthTable<'a> {
    pub table: &'a [PulseWidth; PWE_TABLE_SIZE],
}

impl WritePulseWidthTable<'_> {
    fn frames(&self, _geometry: &Geometry) -> Result<Vec<Payload>, PayloadError> {
        const CHUNK_SIZE: usize = instruction::WritePulseWidthBuf::CHUNK_SIZE;
        Ok((0..PWE_TABLE_SIZE)
            .step_by(CHUNK_SIZE)
            .map(|offset| {
                broadcast(instruction::WritePulseWidthBuf {
                    offset: (offset as u16).into(),
                    widths: std::array::from_fn(|i| self.table[offset + i].pulse_width()),
                })
            })
            .collect())
    }
}

impl_command!(WritePulseWidthTable<'_>);
