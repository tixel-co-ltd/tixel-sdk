use tixel_rs_core::protocol::Tag;
use tixel_rs_core::value::{PULSE_WIDTH_PERIOD, PulseWidth};

use super::WriteBufChunk;
use crate::commands::Command;
use crate::datagram::Expansion;
use crate::error::Error;

pub use tixel_protocol::PWE_TABLE_SIZE;

#[derive(Clone, Debug)]
pub struct SetPulseWidthTable {
    pub table: [PulseWidth; PWE_TABLE_SIZE],
}

impl SetPulseWidthTable {
    #[must_use]
    pub const fn empty_table() -> [PulseWidth; PWE_TABLE_SIZE] {
        [PulseWidth::ZERO; PWE_TABLE_SIZE]
    }
}

impl Default for SetPulseWidthTable {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn default() -> Self {
        Self {
            table: std::array::from_fn(|i| {
                let slots = tixel_rs_core::nalgebra::ComplexField::asin(i as f64 / 255.0)
                    / std::f64::consts::PI
                    * f64::from(PULSE_WIDTH_PERIOD);
                PulseWidth::new(tixel_rs_core::nalgebra::ComplexField::round(slots) as u8)
                    .expect("the arcsine curve stays within half a period")
            }),
        }
    }
}

impl Command for SetPulseWidthTable {
    fn expand(self, expansion: &mut Expansion<'_>) -> Result<(), Error> {
        let table = self.table.map(PulseWidth::pulse_width);
        for (i, data) in table.chunks(WriteBufChunk::MAX_LEN).enumerate() {
            expansion.push_op(&WriteBufChunk {
                tag: Tag::ArrayWritePulseWidthBuf,
                offset: (i * WriteBufChunk::MAX_LEN) as u32,
                data,
            })?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use tixel_rs_core::protocol::Tag;
    use tixel_rs_core::value::PulseWidth;

    use crate::Frames;
    use crate::commands::{Distribution, SetPulseWidthTable};
    use crate::test_support::{geometry, payload, tags};

    #[test]
    fn the_default_table_is_the_boot_arcsine_curve() {
        let table = SetPulseWidthTable::default().table;
        assert_eq!(table[0], PulseWidth::ZERO);
        assert_eq!(table[255], PulseWidth::MAX);
        assert_eq!(table[128].pulse_width(), 43);
        assert!(table.windows(2).all(|w| w[0] <= w[1]));
    }

    #[test]
    fn pulse_width_chunks_cover_the_table_in_order() {
        let table = std::array::from_fn(|i| PulseWidth::new((i / 2) as u8).unwrap());
        let frames = Frames::encode(&geometry(1), SetPulseWidthTable { table }).unwrap();
        let mut covered = Vec::new();
        for i in 0..frames.len() {
            let p = payload(&frames, i, 0);
            let offset = u32::from_le_bytes(p[..4].try_into().unwrap()) as usize;
            let len = u16::from_le_bytes([p[4], p[5]]) as usize;
            assert_eq!(offset, covered.len());
            assert_eq!(p.len(), 6 + len);
            covered.extend_from_slice(&p[6..]);
        }
        assert_eq!(
            covered,
            (0..tixel_protocol::PWE_TABLE_SIZE)
                .map(|i| (i / 2) as u8)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn pulse_width_splits_the_table_into_three_chunks() {
        let table = [PulseWidth::new(0x40).unwrap(); tixel_protocol::PWE_TABLE_SIZE];
        let frames = Frames::encode(&geometry(1), SetPulseWidthTable { table }).unwrap();
        assert_eq!(frames.len(), 3);
        assert!(
            tags(&frames)
                .iter()
                .all(|t| *t == Tag::ArrayWritePulseWidthBuf)
        );
        assert!(
            frames
                .iter()
                .all(|f| f.distribution() == Distribution::Broadcast)
        );
    }

    #[test]
    fn pulse_width_accepts_the_maximum_width() {
        let table = [PulseWidth::MAX; tixel_protocol::PWE_TABLE_SIZE];
        assert!(Frames::encode(&geometry(1), SetPulseWidthTable { table }).is_ok());
    }
}
