use bytes::BytesMut;
use tixel_protocol::WriteBufRequest;
use tixel_rs_core::geometry::Device;
use tixel_rs_core::protocol::Tag;
use tixel_rs_core::value::{PULSE_WIDTH_PERIOD, PulseWidth};
use zerocopy::IntoBytes;

use super::{Operation, sealed};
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

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn boot_pulse_width(i: usize) -> PulseWidth {
    let slots = tixel_rs_core::nalgebra::ComplexField::asin(i as f64 / 255.0)
        / core::f64::consts::PI
        * f64::from(PULSE_WIDTH_PERIOD);
    PulseWidth::new(tixel_rs_core::nalgebra::ComplexField::round(slots) as u8)
        .expect("the arcsine curve stays within half a period")
}

impl Default for SetPulseWidthTable {
    fn default() -> Self {
        Self {
            table: core::array::from_fn(boot_pulse_width),
        }
    }
}

impl Command for SetPulseWidthTable {
    fn expand(self, expansion: &mut Expansion<'_>) -> Result<(), Error> {
        let table = self.table.map(PulseWidth::pulse_width);
        for (i, data) in table.chunks(WritePulseWidthChunk::MAX_LEN).enumerate() {
            expansion.push_op(&WritePulseWidthChunk {
                offset: (i * WritePulseWidthChunk::MAX_LEN) as u32,
                data,
            })?;
        }
        Ok(())
    }
}

struct WritePulseWidthChunk<'a> {
    offset: u32,
    data: &'a [u8],
}

impl WritePulseWidthChunk<'_> {
    const MAX_LEN: usize = crate::instruction::ArrayWritePulseWidthBuf::MAX_CHUNK_SIZE;
}

impl sealed::Sealed for WritePulseWidthChunk<'_> {}

impl Operation for WritePulseWidthChunk<'_> {
    fn tag(&self) -> Tag {
        Tag::ArrayWritePulseWidthBuf
    }

    fn encode(&self, _device: &Device, out: &mut BytesMut) -> Result<(), Error> {
        out.extend_from_slice(WriteBufRequest::new(self.offset, self.data.len() as u16).as_bytes());
        out.extend_from_slice(self.data);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_table_is_the_boot_arcsine_curve() {
        let table = SetPulseWidthTable::default().table;
        assert_eq!(table[0], PulseWidth::ZERO);
        assert_eq!(table[255], PulseWidth::MAX);
        assert_eq!(table[128].pulse_width(), 43);
        assert!(table.windows(2).all(|w| w[0] <= w[1]));
    }
}
