use alloc::vec::Vec;
use bytes::BytesMut;
use tixel_rs_core::geometry::Device;
use tixel_rs_core::protocol::Tag;
use tixel_rs_core::value::Phase;

use super::{Distribution, Operation, checked_device_row, sealed, write_wire_ordered};
use crate::error::Error;

#[derive(Clone, Debug)]
pub struct SetPhaseCorrection {
    pub phases: Vec<Vec<Phase>>,
}

impl sealed::Sealed for SetPhaseCorrection {}

impl Operation for SetPhaseCorrection {
    fn tag(&self) -> Tag {
        Tag::ArrayWritePhaseCorrection
    }

    fn distribution(&self) -> Distribution {
        Distribution::PerDevice
    }

    fn encode(&self, device: &Device, out: &mut BytesMut) -> Result<(), Error> {
        write_wire_ordered(checked_device_row(&self.phases, device)?, out, |p| p.0);
        Ok(())
    }
}
