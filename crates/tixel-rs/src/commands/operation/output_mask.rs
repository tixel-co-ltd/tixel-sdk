use alloc::vec::Vec;
use bytes::BytesMut;
use tixel_rs_core::geometry::Device;
use tixel_rs_core::protocol::Tag;

use super::{Distribution, Operation, checked_device_row, sealed, write_wire_ordered};
use crate::error::Error;

#[derive(Clone, Debug)]
pub struct SetOutputMask {
    pub masks: Vec<Vec<u8>>,
}

impl sealed::Sealed for SetOutputMask {}

impl Operation for SetOutputMask {
    fn tag(&self) -> Tag {
        Tag::ArrayWriteOutputMask
    }

    fn distribution(&self) -> Distribution {
        Distribution::PerDevice
    }

    fn encode(&self, device: &Device, out: &mut BytesMut) -> Result<(), Error> {
        write_wire_ordered(checked_device_row(&self.masks, device)?, out, |&gain| gain);
        Ok(())
    }
}
