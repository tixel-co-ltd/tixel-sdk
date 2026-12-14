use super::{ActivateModulationBank, Command, ConfigModulation, WriteModulationBuffer};
use crate::datagram::Expansion;
use crate::error::Error;
use tixel_rs_core::value::{LoopBehavior, ModulationBank, SamplingConfig, TransitionMode};

#[derive(Clone, Copy, Debug)]
pub struct Modulation<'a> {
    pub bank: ModulationBank,
    pub config: SamplingConfig,
    pub data: &'a [u8],
    pub loop_behavior: LoopBehavior,
    pub transition_mode: TransitionMode,
}

impl<'a> Modulation<'a> {
    #[must_use]
    pub fn new(config: SamplingConfig, data: &'a [u8]) -> Self {
        Self::with_bank(ModulationBank::B0, config, data)
    }

    #[must_use]
    pub fn with_bank(bank: ModulationBank, config: SamplingConfig, data: &'a [u8]) -> Self {
        Self {
            bank,
            config,
            data,
            loop_behavior: LoopBehavior::Infinite,
            transition_mode: TransitionMode::Immediate,
        }
    }
}

impl Command for Modulation<'_> {
    fn expand(self, expansion: &mut Expansion<'_>) -> Result<(), Error> {
        expansion
            .push(WriteModulationBuffer {
                bank: self.bank,
                offset: 0,
                data: self.data,
            })?
            .push(ConfigModulation {
                bank: self.bank,
                config: self.config,
                size: self.data.len(),
                loop_behavior: self.loop_behavior,
            })?
            .push(ActivateModulationBank {
                bank: self.bank,
                transition_mode: self.transition_mode,
            })?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use tixel_rs_core::params::MOD_BUFFER_SAMPLES;
    use tixel_rs_core::protocol::Tag;
    use tixel_rs_core::value::{LoopBehavior, ModulationBank, SamplingConfig, TransitionMode};

    use crate::commands::{Distribution, Modulation};
    use crate::test_support::{freq_1k, geometry, payload, tags};
    use crate::{Error, Frames, PayloadError};

    #[test]
    fn modulation_splits_into_chunks_and_config() {
        let data = vec![0x80u8; 250];
        let frames = Frames::encode(&geometry(1), Modulation::new(freq_1k(), &data)).unwrap();
        assert_eq!(frames.len(), 5);
        let tags = tags(&frames);
        assert_eq!(tags[0], Tag::ArrayWriteModulationBuf);
        assert_eq!(tags[2], Tag::ArrayWriteModulationBuf);
        assert_eq!(tags[3], Tag::ArrayConfigModulation);
        assert_eq!(tags[4], Tag::ArrayChangeModulationBank);
        assert!(
            frames
                .iter()
                .all(|f| f.distribution() == Distribution::Broadcast)
        );
    }

    #[test]
    fn modulation_rejects_oversized_table() {
        let data = vec![0x80u8; MOD_BUFFER_SAMPLES + 1];
        assert!(matches!(
            Frames::encode(&geometry(1), Modulation::new(freq_1k(), &data)),
            Err(Error::InvalidPayload(PayloadError::ModulationSizeOutOfRange { size }))
                if size == MOD_BUFFER_SAMPLES + 1
        ));
    }

    #[test]
    fn modulation_rejects_empty_data() {
        assert!(matches!(
            Frames::encode(&geometry(1), Modulation::new(freq_1k(), &[])),
            Err(Error::InvalidPayload(PayloadError::ModulationDataEmpty))
        ));
    }

    #[test]
    fn modulation_accepts_the_carrier_frequency_as_the_sampling_rate() {
        let data = vec![0x80u8; 4];
        assert!(
            Frames::encode(
                &geometry(1),
                Modulation::new(SamplingConfig::FREQ_40K, &data)
            )
            .is_ok()
        );
    }

    #[test]
    fn modulation_encodes_the_table_length_and_divider() {
        let data = vec![0x80u8; 4];
        let frames = Frames::encode(&geometry(1), Modulation::new(freq_1k(), &data)).unwrap();
        assert_eq!(tags(&frames)[1], Tag::ArrayConfigModulation);
        assert_eq!(payload(&frames, 1, 0), vec![0, 0, 4, 0, 40, 0, 0, 0]);
    }

    #[test]
    fn modulation_writes_into_the_requested_bank() {
        let geometry = geometry(1);
        let data = vec![0x80u8; 4];
        let back = Frames::encode(
            &geometry,
            Modulation {
                loop_behavior: LoopBehavior::ONCE,
                transition_mode: TransitionMode::SyncIdx,
                ..Modulation::with_bank(ModulationBank::B1, freq_1k(), &data)
            },
        )
        .unwrap();
        assert_eq!(
            &payload(&back, 0, 0)[..4],
            &(MOD_BUFFER_SAMPLES as u32).to_le_bytes()
        );
        assert_eq!(payload(&back, 1, 0), vec![1, 0, 4, 0, 40, 0, 1, 0]);
        assert_eq!(payload(&back, 2, 0), vec![1, 1]);

        let front = Frames::encode(
            &geometry,
            Modulation {
                transition_mode: TransitionMode::Ext,
                ..Modulation::new(freq_1k(), &data)
            },
        )
        .unwrap();
        assert_eq!(&payload(&front, 0, 0)[..4], &[0, 0, 0, 0]);
        assert_eq!(payload(&front, 2, 0), vec![0, 2]);
    }
}
