use bytes::BytesMut;
use tixel_protocol::{ChangeModulationBankRequest, ConfigModulationRequest};
use tixel_rs_core::geometry::Device;
use tixel_rs_core::params::MOD_BUFFER_SAMPLES;
use tixel_rs_core::protocol::Tag;
use tixel_rs_core::value::{LoopBehavior, ModulationBank, SamplingConfig, TransitionMode};
use zerocopy::IntoBytes;

use super::{Operation, Timing, WriteBufChunk, sealed};
use crate::commands::Command;
use crate::datagram::Expansion;
use crate::error::{Error, PayloadError};

#[derive(Clone, Debug)]
pub struct WriteModulationBuffer<'a> {
    pub bank: ModulationBank,
    pub offset: usize,
    pub data: &'a [u8],
}

impl Command for WriteModulationBuffer<'_> {
    fn expand(self, expansion: &mut Expansion<'_>) -> Result<(), Error> {
        if self.data.is_empty() {
            return Err(PayloadError::ModulationDataEmpty.into());
        }
        if self.offset.saturating_add(self.data.len()) > MOD_BUFFER_SAMPLES {
            return Err(PayloadError::ModulationSizeOutOfRange {
                size: self.offset.saturating_add(self.data.len()),
            }
            .into());
        }
        let base = usize::from(self.bank.as_u8()) * MOD_BUFFER_SAMPLES + self.offset;
        for (i, data) in self.data.chunks(WriteBufChunk::MAX_LEN).enumerate() {
            expansion.push_op(&WriteBufChunk {
                tag: Tag::ArrayWriteModulationBuf,
                offset: (base + i * WriteBufChunk::MAX_LEN) as u32,
                data,
            })?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ConfigModulation {
    pub bank: ModulationBank,
    pub config: SamplingConfig,
    pub size: usize,
    pub loop_behavior: LoopBehavior,
}

impl sealed::Sealed for ConfigModulation {}

impl Operation for ConfigModulation {
    fn tag(&self) -> Tag {
        Tag::ArrayConfigModulation
    }

    fn encode(&self, _device: &Device, out: &mut BytesMut) -> Result<(), Error> {
        if self.size == 0 {
            return Err(PayloadError::ModulationDataEmpty.into());
        }
        if self.size > MOD_BUFFER_SAMPLES {
            return Err(PayloadError::ModulationSizeOutOfRange { size: self.size }.into());
        }
        out.extend_from_slice(
            ConfigModulationRequest {
                bank: self.bank,
                reserved: 0,
                size: (self.size as u16).into(),
                divider: self.config.divide().get().into(),
                rep: self.loop_behavior.to_wire().into(),
            }
            .as_bytes(),
        );
        Ok(())
    }

    #[allow(private_interfaces)]
    fn timing(&self) -> Option<Timing> {
        Some(Timing::ModulationDivider(self.config.divide().get()))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ActivateModulationBank {
    pub bank: ModulationBank,
    pub transition_mode: TransitionMode,
}

impl sealed::Sealed for ActivateModulationBank {}

impl Operation for ActivateModulationBank {
    fn tag(&self) -> Tag {
        Tag::ArrayChangeModulationBank
    }

    fn encode(&self, _device: &Device, out: &mut BytesMut) -> Result<(), Error> {
        out.extend_from_slice(
            ChangeModulationBankRequest {
                bank: self.bank,
                transition_mode: self.transition_mode.to_wire(),
            }
            .as_bytes(),
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use tixel_rs_core::params::MOD_BUFFER_SAMPLES;
    use tixel_rs_core::value::ModulationBank;

    use crate::Frames;
    use crate::test_support::{geometry, payload};

    #[test]
    fn write_modulation_buffer_offsets_into_the_bank() {
        let data = vec![0x80u8; 4];
        let frames = Frames::encode(
            &geometry(1),
            crate::commands::WriteModulationBuffer {
                bank: ModulationBank::B1,
                offset: 7,
                data: &data,
            },
        )
        .unwrap();
        assert_eq!(
            &payload(&frames, 0, 0)[..6],
            &[
                ((MOD_BUFFER_SAMPLES + 7) as u32).to_le_bytes().as_slice(),
                &4u16.to_le_bytes()
            ]
            .concat()[..]
        );
    }
}
