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

#[cfg(test)]
mod tests {
    use tixel_protocol::OUTPUT_MASK_ALL_ON;

    use crate::test_support::{geometry, payload};
    use crate::{Frames, PayloadError};

    use super::*;

    #[test]
    fn output_mask_packs_one_bit_per_transducer_into_a_u16_per_block() {
        let masks: Vec<Vec<bool>> = (0..2)
            .map(|unit| {
                (0..Tixel::NUM_TRANSDUCERS)
                    .map(|i| (unit + i) % 3 == 0)
                    .collect()
            })
            .collect();
        let frames = Frames::encode(&geometry(2), SetOutputMask { masks }).unwrap();

        assert_eq!(frames.len(), 1);
        let frame = frames.frame(0).unwrap();
        assert_eq!(frame.datagrams()[0].tag, Tag::ArrayWriteOutputMask);
        assert_eq!(frame.distribution(), Distribution::PerDevice);
        assert_eq!(frame.datagrams().len(), 2);
        for (unit, datagram) in frame.datagrams().iter().enumerate() {
            let payload = datagram.payload();
            assert_eq!(payload.len(), OUTPUT_MASK_UNIT_SIZE);
            for idx in 0..Tixel::NUM_TRANSDUCERS {
                let wire = Tixel::wire_index(idx);
                let block = wire / TRANSDUCERS_PER_BLOCK;
                let bits = u16::from_le_bytes([payload[2 * block], payload[2 * block + 1]]);
                assert_eq!(
                    bits >> (wire % TRANSDUCERS_PER_BLOCK) & 1 == 1,
                    (unit + idx) % 3 == 0
                );
            }
        }
    }

    #[test]
    fn output_mask_rejects_a_buffer_that_does_not_match_the_geometry() {
        let masks = vec![vec![true; Tixel::NUM_TRANSDUCERS]];
        assert!(matches!(
            Frames::encode(&geometry(2), SetOutputMask { masks }),
            Err(Error::InvalidPayload(
                PayloadError::DeviceDataOutOfRange { .. }
            ))
        ));

        let masks = vec![vec![true; 8]];
        assert!(matches!(
            Frames::encode(&geometry(1), SetOutputMask { masks }),
            Err(Error::InvalidPayload(
                PayloadError::TransducerCountMismatch { .. }
            ))
        ));
    }

    #[test]
    fn the_default_output_mask_buffer_passes_every_transducer() {
        let geometry = geometry(1);
        let masks = geometry.output_mask_buffer();
        assert!(masks[0].iter().all(|&on| on));
        let frames = Frames::encode(&geometry, SetOutputMask { masks }).unwrap();
        assert!(
            payload(&frames, 0, 0)
                .chunks(2)
                .all(|b| u16::from_le_bytes([b[0], b[1]]) == OUTPUT_MASK_ALL_ON)
        );
    }
}
