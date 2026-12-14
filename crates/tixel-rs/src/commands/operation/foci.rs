use bytes::BytesMut;
use tixel_protocol::{
    ConfigFociPatternRequest, ConfigFociTransducersRequest, FOCUS_COORD_LIMIT, FOCUS_LSB_MM,
    FocusWord, MAX_COORD_SHIFT, MAX_FOCI, PATTERN_MAX_SAMPLES, SOUND_SPEED_SCALE,
    WritePatternFociRequest,
};
use tixel_rs_core::common::Velocity;
use tixel_rs_core::geometry::{Device, Point3, Tixel};
use tixel_rs_core::protocol::Tag;
use tixel_rs_core::value::{ControlPoints, PatternBank};
use zerocopy::IntoBytes;

use super::{Distribution, Operation, check_device_layout, sealed};
use crate::commands::Command;
use crate::datagram::Expansion;
use crate::error::{Error, PayloadError};

#[derive(Clone, Copy, Debug)]
pub struct ConfigFociPattern {
    pub num_foci: u8,
    pub coord_shift: u8,
    pub sound_speed: Velocity,
}

impl sealed::Sealed for ConfigFociPattern {}

impl Operation for ConfigFociPattern {
    fn tag(&self) -> Tag {
        Tag::ArrayConfigFociPattern
    }

    fn encode(&self, _device: &Device, out: &mut BytesMut) -> Result<(), Error> {
        if self.num_foci == 0 || self.num_foci > MAX_FOCI {
            return Err(PayloadError::NumFociOutOfRange {
                num_foci: usize::from(self.num_foci),
            }
            .into());
        }
        if self.coord_shift > MAX_COORD_SHIFT {
            return Err(PayloadError::FociCoordShiftOutOfRange {
                coord_shift: self.coord_shift,
            }
            .into());
        }
        let sound_speed = tixel_rs_core::nalgebra::ComplexField::round(
            self.sound_speed.m_s() * SOUND_SPEED_SCALE,
        );
        if !(1.0..=f32::from(u16::MAX)).contains(&sound_speed) {
            return Err(PayloadError::SoundSpeedOutOfRange {
                mm_per_s: self.sound_speed.mm_s(),
            }
            .into());
        }
        out.extend_from_slice(
            ConfigFociPatternRequest {
                num_foci: self.num_foci,
                coord_shift: self.coord_shift,
                sound_speed: (sound_speed as u16).into(),
            }
            .as_bytes(),
        );
        Ok(())
    }
}

#[doc(hidden)]
#[derive(Clone, Copy, Debug)]
pub struct ConfigFociTransducers {
    pub block_id: u8,
}

impl sealed::Sealed for ConfigFociTransducers {}

impl Operation for ConfigFociTransducers {
    fn tag(&self) -> Tag {
        Tag::ArrayConfigFociTransducers
    }

    fn distribution(&self) -> Distribution {
        Distribution::PerDevice
    }

    fn encode(&self, device: &Device, out: &mut BytesMut) -> Result<(), Error> {
        check_device_layout(device)?;
        if self.block_id == 0 || usize::from(self.block_id) > Tixel::BLOCKS_PER_LANE {
            return Err(PayloadError::FociBlockIdOutOfRange {
                block_id: self.block_id,
            }
            .into());
        }

        out.extend_from_slice(
            ConfigFociTransducersRequest {
                block_id: self.block_id,
                reserved: 0,
            }
            .as_bytes(),
        );
        for lane in 0..Tixel::LANES {
            for transducer in 0..Tixel::TRANSDUCERS_PER_BLOCK {
                let wire = lane * Tixel::TRANSDUCERS_PER_LANE
                    + (usize::from(self.block_id) - 1) * Tixel::TRANSDUCERS_PER_BLOCK
                    + transducer;
                let position = device.position(Tixel::grid_index(wire));
                out.extend_from_slice(&encode_focus(position, 0)?.to_le_bytes());
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub struct WriteFociBuffer<'a> {
    pub bank: PatternBank,
    pub start_index: usize,
    pub points: &'a [ControlPoints],
}

impl Command for WriteFociBuffer<'_> {
    fn expand(self, expansion: &mut Expansion<'_>) -> Result<(), Error> {
        let chunk = samples_per_frame(usize::from(num_foci(self.points)?));
        for (i, points) in self.points.chunks(chunk).enumerate() {
            let index = self.start_index.saturating_add(i * chunk);
            if index.saturating_add(points.len()) > usize::from(PATTERN_MAX_SAMPLES) {
                return Err(PayloadError::PatternIndexOutOfRange {
                    index: u16::try_from(index).unwrap_or(u16::MAX),
                }
                .into());
            }
            expansion.push_op(&WriteFociChunk {
                bank: self.bank,
                index: index as u16,
                points,
            })?;
        }
        Ok(())
    }
}

pub(crate) fn num_foci(points: &[ControlPoints]) -> Result<u8, PayloadError> {
    let Some(first) = points.first() else {
        return Err(PayloadError::FociEmpty);
    };
    let expected = first.points.len();
    let num_foci = u8::try_from(expected)
        .ok()
        .filter(|n| (1..=MAX_FOCI).contains(n))
        .ok_or(PayloadError::NumFociOutOfRange { num_foci: expected })?;
    if let Some((index, got)) = points
        .iter()
        .map(|cp| cp.points.len())
        .enumerate()
        .find(|&(_, len)| len != expected)
    {
        return Err(PayloadError::NumFociMismatch {
            index,
            expected,
            got,
        });
    }
    Ok(num_foci)
}

struct WriteFociChunk<'a> {
    bank: PatternBank,
    index: u16,
    points: &'a [ControlPoints],
}

impl sealed::Sealed for WriteFociChunk<'_> {}

impl Operation for WriteFociChunk<'_> {
    fn tag(&self) -> Tag {
        Tag::ArrayWritePatternFoci
    }

    fn encode(&self, _device: &Device, out: &mut BytesMut) -> Result<(), Error> {
        out.extend_from_slice(
            WritePatternFociRequest {
                bank: self.bank,
                count: self.points.len() as u8,
                index: self.index.into(),
            }
            .as_bytes(),
        );
        for sample in self.points {
            for (order, focus) in sample.points.iter().enumerate() {
                let trailer = if order == 0 {
                    sample.intensity.0
                } else {
                    focus.phase_offset.0
                };
                out.extend_from_slice(&encode_focus(focus.point, trailer)?.to_le_bytes());
            }
        }
        Ok(())
    }
}

pub(crate) fn quantize(mm: f32) -> Result<i32, PayloadError> {
    let units = tixel_rs_core::nalgebra::ComplexField::round(mm / FOCUS_LSB_MM);
    if !units.is_finite() || units.abs() > FOCUS_COORD_LIMIT as f32 {
        return Err(PayloadError::FociCoordOutOfRange { mm });
    }
    Ok(units as i32)
}

fn encode_focus(point: Point3<f32>, trailer: u8) -> Result<FocusWord, Error> {
    Ok(FocusWord::new()
        .with_x(quantize(point.x)?)
        .with_y(quantize(point.y)?)
        .with_z(quantize(point.z)?)
        .with_trailer(trailer))
}

const FOCI_UART_PAYLOAD_LIMIT: usize = 124;

#[must_use]
const fn samples_per_frame(num_foci: usize) -> usize {
    (FOCI_UART_PAYLOAD_LIMIT - size_of::<WritePatternFociRequest>())
        / (size_of::<FocusWord>() * num_foci)
}

#[cfg(test)]
mod tests {
    use tixel_rs_core::geometry::Geometry;
    use tixel_rs_core::value::{ControlPoint, Intensity, Phase};

    use crate::datagram::Frames;
    use crate::test_support::{geometry, payload};

    use super::*;

    #[test]
    fn a_sound_speed_that_is_not_a_number_is_rejected() {
        let geometry = Geometry::new(alloc::vec![Tixel::default()]);

        let encoded = Frames::encode(
            &geometry,
            ConfigFociPattern {
                num_foci: 1,
                coord_shift: 0,
                sound_speed: Velocity::from_m_s(f32::NAN),
            },
        );

        assert!(matches!(
            encoded,
            Err(Error::InvalidPayload(
                PayloadError::SoundSpeedOutOfRange { .. }
            ))
        ));
    }

    #[test]
    fn config_foci_transducers_carries_one_lane_slot_per_lane_in_wire_order() {
        let geometry = geometry(1);
        let op = ConfigFociTransducers { block_id: 2 };
        let mut buf = BytesMut::new();
        op.encode(&geometry[0], &mut buf).unwrap();
        assert_eq!(buf.len(), 2 + 4 * 14 * 8);
        assert_eq!(&buf[..2], &[2, 0]);

        let decode = |raw: u64, shift: u32| {
            let v = ((raw >> shift) & 0x3_FFFF) as u32;
            if v & 0x2_0000 == 0 {
                v as i32
            } else {
                (v | 0xFFFC_0000) as i32
            }
        };
        for lane in 0..Tixel::LANES {
            for transducer in 0..Tixel::TRANSDUCERS_PER_BLOCK {
                let entry = 2 + (lane * Tixel::TRANSDUCERS_PER_BLOCK + transducer) * 8;
                let raw = u64::from_le_bytes(buf[entry..entry + 8].try_into().unwrap());
                let wire = lane * Tixel::TRANSDUCERS_PER_LANE + 14 + transducer;
                let expected = geometry[0].position(Tixel::grid_index(wire));
                assert_eq!(decode(raw, 0), (expected.x / 0.025).round() as i32);
                assert_eq!(decode(raw, 18), (expected.y / 0.025).round() as i32);
                assert_eq!(decode(raw, 36), (expected.z / 0.025).round() as i32);
                assert_eq!(raw >> 54, 0);
            }
        }
    }

    #[test]
    fn write_foci_buffer_packs_the_intensity_into_the_first_focus_and_offsets_after_it() {
        let origin = crate::Point3::new(0.0, 0.0, 150.0);
        let points = vec![ControlPoints::new(
            [
                ControlPoint::from(origin),
                ControlPoint::new(origin, Phase(0x30)),
            ],
            Intensity(0x5A),
        )];
        let frames = Frames::encode(
            &geometry(1),
            WriteFociBuffer {
                bank: PatternBank::B0,
                start_index: 0,
                points: &points,
            },
        )
        .unwrap();
        let buf = payload(&frames, 0, 0);
        assert_eq!(buf.len(), 4 + 2 * 8);
        let first = u64::from_le_bytes(buf[4..12].try_into().unwrap());
        let second = u64::from_le_bytes(buf[12..20].try_into().unwrap());
        assert_eq!((first >> 54) as u8, 0x5A);
        assert_eq!((second >> 54) as u8, 0x30);
        assert_eq!((first >> 36) & 0x3_FFFF, 6000);
    }
}
