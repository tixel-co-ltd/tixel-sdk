use alloc::vec::Vec;
use bytes::BytesMut;
use tixel_protocol::{OUTPUT_MASK_BLOCK_SIZE, OUTPUT_MASK_UNIT_SIZE, TRANSDUCERS_PER_BLOCK};
use tixel_rs_core::geometry::{Device, Tixel};
use tixel_rs_core::protocol::Tag;

use super::{Distribution, Operation, checked_device_row, sealed};
use crate::error::Error;

#[derive(Clone, Debug)]
pub struct SetOutputMask {
    pub masks: Vec<Vec<bool>>,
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
        let row = checked_device_row(&self.masks, device)?;
        let start = out.len();
        out.resize(start + OUTPUT_MASK_UNIT_SIZE, 0);
        let buf = &mut out[start..];
        for (idx, &on) in row.iter().enumerate() {
            let wire = Tixel::wire_index(idx);
            let bit = wire % TRANSDUCERS_PER_BLOCK;
            buf[wire / TRANSDUCERS_PER_BLOCK * OUTPUT_MASK_BLOCK_SIZE + bit / 8] |=
                u8::from(on) << (bit % 8);
        }
        Ok(())
    }
}
