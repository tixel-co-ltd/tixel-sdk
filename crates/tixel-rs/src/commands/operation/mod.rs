mod control;
mod foci;
mod modulation;
mod output_mask;
mod pattern;
mod phase_correction;
mod pulse_width;
mod silencer;

pub use control::{Clear, ConfigureFociGeometry, ReleaseFailsafe, Synchronize};
pub use foci::{ConfigFociPattern, ConfigFociTransducers, WriteFociBuffer};
pub(crate) use foci::{num_foci, quantize};
pub use modulation::{ActivateModulationBank, ConfigModulation, WriteModulationBuffer};
pub use output_mask::SetOutputMask;
pub(crate) use pattern::HoldPattern;
pub use pattern::{
    ActivatePatternBank, ConfigPattern, WritePatternFused, WritePatternIntensity,
    WritePatternPacked, WritePatternPhase,
};
pub use phase_correction::SetPhaseCorrection;
pub use pulse_width::{PWE_TABLE_SIZE, SetPulseWidthTable};
pub use silencer::{FixedCompletionTime, FixedUpdateRate, SetSilencer, SilencerConfig};

use alloc::vec::Vec;
use bytes::BytesMut;
use tixel_protocol::{ARRAY_WRITE_BUF_MAX_CHUNK, WriteBufRequest};
use tixel_rs_core::geometry::{Device, Tixel};
use tixel_rs_core::protocol::Tag;
use tixel_rs_core::value::{Intensity, PatternIntensity};
use zerocopy::IntoBytes;

use crate::error::{Error, PayloadError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Distribution {
    Broadcast,
    PerDevice,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Timing {
    PatternDivider(u16),
    ModulationDivider(u16),
    SilencerCompletion {
        phase_steps: u16,
        intensity_steps: u16,
    },
}

pub(crate) mod sealed {
    pub trait Sealed {}
}

pub trait Operation: sealed::Sealed {
    fn tag(&self) -> Tag;

    fn distribution(&self) -> Distribution {
        Distribution::Broadcast
    }

    fn encode(&self, device: &Device, out: &mut BytesMut) -> Result<(), Error>;

    #[doc(hidden)]
    #[allow(private_interfaces)]
    fn timing(&self) -> Option<Timing> {
        None
    }
}

impl<O: Operation + ?Sized> sealed::Sealed for &O {}

impl<O: Operation + ?Sized> Operation for &O {
    fn tag(&self) -> Tag {
        (**self).tag()
    }

    fn distribution(&self) -> Distribution {
        (**self).distribution()
    }

    fn encode(&self, device: &Device, out: &mut BytesMut) -> Result<(), Error> {
        (**self).encode(device, out)
    }

    #[allow(private_interfaces)]
    fn timing(&self) -> Option<Timing> {
        (**self).timing()
    }
}

struct WriteBufChunk<'a> {
    tag: Tag,
    offset: u32,
    data: &'a [u8],
}

impl WriteBufChunk<'_> {
    const MAX_LEN: usize = ARRAY_WRITE_BUF_MAX_CHUNK;
}

impl sealed::Sealed for WriteBufChunk<'_> {}

impl Operation for WriteBufChunk<'_> {
    fn tag(&self) -> Tag {
        self.tag
    }

    fn encode(&self, _device: &Device, out: &mut BytesMut) -> Result<(), Error> {
        out.extend_from_slice(WriteBufRequest::new(self.offset, self.data.len() as u16).as_bytes());
        out.extend_from_slice(self.data);
        Ok(())
    }
}

fn check_device_layout(device: &Device) -> Result<(), Error> {
    if device.num_transducers() != Tixel::NUM_TRANSDUCERS {
        return Err(PayloadError::UnsupportedDeviceLayout {
            device: device.idx(),
            num_transducers: device.num_transducers(),
        }
        .into());
    }
    Ok(())
}

pub(crate) fn checked_intensity_row(
    intensities: PatternIntensity<'_>,
    device: &Device,
) -> Result<[Intensity; Tixel::NUM_TRANSDUCERS], Error> {
    match intensities {
        PatternIntensity::Uniform(intensity) => {
            check_device_layout(device)?;
            Ok([intensity; Tixel::NUM_TRANSDUCERS])
        }
        PatternIntensity::PerDevice(rows) => Ok(checked_device_row(rows, device)?
            .try_into()
            .expect("checked_device_row returns a full row")),
    }
}

pub(crate) fn checked_device_row<'a, T>(
    data: &'a [Vec<T>],
    device: &Device,
) -> Result<&'a [T], Error> {
    check_device_layout(device)?;
    let row = data
        .get(device.idx())
        .ok_or(PayloadError::DeviceDataOutOfRange {
            device: device.idx(),
            len: data.len(),
        })?;
    if row.len() != device.num_transducers() {
        return Err(PayloadError::TransducerCountMismatch {
            device: device.idx(),
            got: row.len(),
            expected: device.num_transducers(),
        }
        .into());
    }
    Ok(row)
}

pub(crate) fn write_wire_ordered<T>(row: &[T], out: &mut BytesMut, mut byte: impl FnMut(&T) -> u8) {
    let start = out.len();
    out.resize(start + Tixel::NUM_TRANSDUCERS, 0);
    let buf = &mut out[start..];
    for (idx, value) in row.iter().enumerate() {
        buf[Tixel::wire_index(idx)] = byte(value);
    }
}
