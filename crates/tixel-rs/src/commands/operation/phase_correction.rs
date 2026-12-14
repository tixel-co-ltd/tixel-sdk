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

#[cfg(test)]
mod tests {
    use crate::test_support::geometry;
    use crate::{Frames, PayloadError, Tixel};

    use super::*;

    #[test]
    fn phase_correction_sends_one_offset_per_transducer_of_every_unit() {
        let phases: Vec<Vec<Phase>> = (0..2)
            .map(|unit| {
                (0..Tixel::NUM_TRANSDUCERS)
                    .map(|i| Phase((unit * 2 + i) as u8))
                    .collect()
            })
            .collect();
        let frames = Frames::encode(&geometry(2), SetPhaseCorrection { phases }).unwrap();

        assert_eq!(frames.len(), 1);
        let frame = frames.frame(0).unwrap();
        assert_eq!(frame.datagrams()[0].tag, Tag::ArrayWritePhaseCorrection);
        assert_eq!(frame.distribution(), Distribution::PerDevice);
        assert_eq!(frame.datagrams().len(), 2);
        for (unit, datagram) in frame.datagrams().iter().enumerate() {
            let payload = datagram.payload();
            assert_eq!(payload.len(), Tixel::NUM_TRANSDUCERS);
            for idx in 0..Tixel::NUM_TRANSDUCERS {
                assert_eq!(payload[Tixel::wire_index(idx)], (unit * 2 + idx) as u8);
            }
        }
    }

    #[test]
    fn phase_correction_rejects_a_buffer_that_does_not_match_the_geometry() {
        let phases = vec![vec![Phase::ZERO; Tixel::NUM_TRANSDUCERS]];
        assert!(matches!(
            Frames::encode(&geometry(2), SetPhaseCorrection { phases }),
            Err(Error::InvalidPayload(
                PayloadError::DeviceDataOutOfRange { .. }
            ))
        ));

        let phases = vec![vec![Phase::ZERO; 8]];
        assert!(matches!(
            Frames::encode(&geometry(1), SetPhaseCorrection { phases }),
            Err(Error::InvalidPayload(
                PayloadError::TransducerCountMismatch {
                    device: 0,
                    got: 8,
                    ..
                }
            ))
        ));
    }
}
