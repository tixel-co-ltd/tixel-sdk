use tixel_protocol::{
    ChangeModulationBankRequest, ChangePatternBankRequest, ConfigFociPatternRequest,
    ConfigModulationRequest, ConfigPatternRequest, ConfigSilencerRequest, ErrorKind, FocusWord,
    Intensity, MAX_COORD_SHIFT, MAX_FOCI, MAX_PULSE_WIDTH, MOD_BUF_SIZE, OUTPUT_MASK_BLOCK_SIZE,
    OUTPUT_MASK_LANE_SIZE, PATTERN_DATA_SIZE, PATTERN_FUSED_LANE_SIZE, PATTERN_MAX_SAMPLES,
    PWE_TABLE_SIZE, Phase, SILENCER_FLAG_STRICT_MODE, SILENCER_FLAGS_MASK,
    SILENCER_MODE_FIXED_COMPLETION_TIME, SILENCER_MODE_MAX, Tag, TransitionMode,
    WritePatternComponentRequest, WritePatternFociRequest, WritePatternFusedRequest,
    unpack_emission,
};
use zerocopy::little_endian::U32;
use zerocopy::{Immutable, KnownLayout, TryFromBytes};

use super::{Block, CHANNELS, SAMPLES, sample_slot};
use crate::foci::{FociConfig, Position, expand_foci};
use crate::playback::{BankChange, NUM_BANKS, PlaybackConfig};
use crate::silencer::SilencerSettings;

impl Block {
    pub(crate) fn handle(&mut self, tag: Tag, payload: &[u8]) -> ErrorKind {
        match self.dispatch(tag, payload) {
            Ok(()) => ErrorKind::NoError,
            Err(kind) => kind,
        }
    }

    fn dispatch(&mut self, tag: Tag, payload: &[u8]) -> Result<(), ErrorKind> {
        match tag {
            Tag::ArrayWritePatternPhase
            | Tag::ArrayWritePatternIntensity
            | Tag::ArrayWritePatternPacked => self.write_pattern(tag, payload),
            Tag::ArrayWritePatternFused => self.write_pattern_fused(payload),
            Tag::ArrayConfigPattern => self.config_pattern(payload),
            Tag::ArrayChangePatternBank => self.change_pattern_bank(payload),
            Tag::ArrayConfigFociPattern => self.config_foci_pattern(payload),
            Tag::ArrayConfigFociTransducers => self.config_foci_transducers(payload),
            Tag::ArrayWritePatternFoci => self.write_pattern_foci(payload),
            Tag::ArrayWriteModulationBuf => {
                let (offset, data) = buffer_write(payload, NUM_BANKS * MOD_BUF_SIZE)?;
                self.modulation[offset..offset + data.len()].copy_from_slice(data);
                Ok(())
            }
            Tag::ArrayConfigModulation => self.config_modulation(payload),
            Tag::ArrayChangeModulationBank => self.change_modulation_bank(payload),
            Tag::ArrayWritePulseWidthBuf => {
                let (offset, data) = buffer_write(payload, PWE_TABLE_SIZE)?;
                if data.iter().any(|&w| w > MAX_PULSE_WIDTH) {
                    return Err(ErrorKind::InvalidPulseWidth);
                }
                self.pulse_width[offset..offset + data.len()].copy_from_slice(data);
                Ok(())
            }
            Tag::ArrayWriteOutputMask => {
                if payload.len() < OUTPUT_MASK_LANE_SIZE {
                    return Err(ErrorKind::InvalidPacketSize);
                }
                let at = usize::from(self.block_id - 1) * OUTPUT_MASK_BLOCK_SIZE;
                let bits = u16::from_le_bytes([payload[at], payload[at + 1]]);
                self.mask = core::array::from_fn(|ch| bits >> ch & 1 == 1);
                Ok(())
            }
            Tag::ArrayWritePhaseCorrection => {
                if payload.len() < PATTERN_DATA_SIZE {
                    return Err(ErrorKind::InvalidPacketSize);
                }
                self.correction = self.own(payload).try_into().expect("one block's slice");
                Ok(())
            }
            Tag::ArrayStorePhaseCorrection => {
                self.stored_correction = Some(self.correction);
                Ok(())
            }
            Tag::ArrayRestorePhaseCorrection => {
                self.correction = self
                    .stored_correction
                    .ok_or(ErrorKind::PhaseCorrectionNotStored)?;
                Ok(())
            }
            Tag::ArrayConfigSilencer => self.config_silencer(payload),
            Tag::ArrayClear => {
                self.clear();
                Ok(())
            }
            Tag::ArrayRealign => {
                self.realign();
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn write_pattern(&mut self, tag: Tag, payload: &[u8]) -> Result<(), ErrorKind> {
        let (req, data) = parse::<WritePatternComponentRequest>(payload)?;
        if data.len() < PATTERN_DATA_SIZE {
            return Err(ErrorKind::InvalidPacketSize);
        }
        let slot = sample_target(req.bank.as_u8(), req.index.get())?;
        let values = self.own(data);
        let phases = &mut self.pattern_phases[slot];
        let intensities = &mut self.pattern_intensities[slot];
        for ((phase, intensity), &value) in phases.iter_mut().zip(intensities).zip(values) {
            match tag {
                Tag::ArrayWritePatternPhase => *phase = Phase(value),
                Tag::ArrayWritePatternIntensity => *intensity = Intensity(value),
                _ => (*phase, *intensity) = unpack_emission(value),
            }
        }
        Ok(())
    }

    fn write_pattern_fused(&mut self, payload: &[u8]) -> Result<(), ErrorKind> {
        let (req, data) = parse::<WritePatternFusedRequest>(payload)?;
        if data.len() != PATTERN_FUSED_LANE_SIZE {
            return Err(ErrorKind::InvalidPacketSize);
        }
        let change = bank_change(req.bank.as_u8(), req.transition_mode)?;
        let mut configs = self.pattern_configs;
        configs[usize::from(req.bank.as_u8())] = PlaybackConfig::STATIC;
        let usage = usage_after(self.pattern_usage, change, &configs);
        check_strict(
            self.strict,
            (&configs, usage),
            (&self.modulation_configs, self.modulation_usage),
        )?;
        let (phases, intensities) = data.split_at(PATTERN_DATA_SIZE);
        let (phases, intensities) = (self.own(phases), self.own(intensities));
        let slot = sample_slot(req.bank.as_u8(), 0);
        for (dst, &phase) in self.pattern_phases[slot].iter_mut().zip(phases) {
            *dst = Phase(phase);
        }
        for (dst, &intensity) in self.pattern_intensities[slot].iter_mut().zip(intensities) {
            *dst = Intensity(intensity);
        }
        self.pattern_configs = configs;
        self.pattern_usage = usage;
        self.playback.request(change);
        Ok(())
    }

    fn config_pattern(&mut self, payload: &[u8]) -> Result<(), ErrorKind> {
        let (req, _) = parse::<ConfigPatternRequest>(payload)?;
        let size = req.size.get();
        if size == 0 || size > PATTERN_MAX_SAMPLES {
            return Err(ErrorKind::InvalidSize);
        }
        let mut configs = self.pattern_configs;
        configs[usize::from(req.bank.as_u8())] =
            PlaybackConfig::new(req.divider.get(), size, req.rep.get());
        check_strict(
            self.strict,
            (&configs, self.pattern_usage),
            (&self.modulation_configs, self.modulation_usage),
        )?;
        self.pattern_configs = configs;
        Ok(())
    }

    fn change_pattern_bank(&mut self, payload: &[u8]) -> Result<(), ErrorKind> {
        let (req, _) = parse::<ChangePatternBankRequest>(payload)?;
        let change = bank_change(req.bank.as_u8(), req.transition_mode)?;
        let usage = usage_after(self.pattern_usage, change, &self.pattern_configs);
        check_strict(
            self.strict,
            (&self.pattern_configs, usage),
            (&self.modulation_configs, self.modulation_usage),
        )?;
        self.pattern_usage = usage;
        self.playback.request(change);
        Ok(())
    }

    fn config_modulation(&mut self, payload: &[u8]) -> Result<(), ErrorKind> {
        let (req, _) = parse::<ConfigModulationRequest>(payload)?;
        let size = req.size.get();
        if size == 0 || usize::from(size) > MOD_BUF_SIZE {
            return Err(ErrorKind::InvalidSize);
        }
        let mut configs = self.modulation_configs;
        configs[usize::from(req.bank.as_u8())] =
            PlaybackConfig::new(req.divider.get(), size, req.rep.get());
        check_strict(
            self.strict,
            (&self.pattern_configs, self.pattern_usage),
            (&configs, self.modulation_usage),
        )?;
        self.modulation_configs = configs;
        Ok(())
    }

    fn change_modulation_bank(&mut self, payload: &[u8]) -> Result<(), ErrorKind> {
        let (req, _) = parse::<ChangeModulationBankRequest>(payload)?;
        let change = bank_change(req.bank.as_u8(), req.transition_mode)?;
        let usage = usage_after(self.modulation_usage, change, &self.modulation_configs);
        check_strict(
            self.strict,
            (&self.pattern_configs, self.pattern_usage),
            (&self.modulation_configs, usage),
        )?;
        self.modulation_usage = usage;
        self.modulation_playback.request(change);
        Ok(())
    }

    fn config_silencer(&mut self, payload: &[u8]) -> Result<(), ErrorKind> {
        let (req, _) = parse::<ConfigSilencerRequest>(payload)?;
        if req.mode > SILENCER_MODE_MAX || req.flags & !SILENCER_FLAGS_MASK != 0 {
            return Err(ErrorKind::InvalidSilencerMode);
        }
        let (phase, intensity) = (req.phase_value.get(), req.intensity_value.get());
        if phase == 0 || intensity == 0 {
            return Err(ErrorKind::InvalidSilencerValue);
        }
        let strict = (req.mode == SILENCER_MODE_FIXED_COMPLETION_TIME
            && req.flags & SILENCER_FLAG_STRICT_MODE != 0)
            .then_some(Completion { phase, intensity });
        check_strict(
            strict,
            (&self.pattern_configs, self.pattern_usage),
            (&self.modulation_configs, self.modulation_usage),
        )?;
        self.strict = strict;
        self.silencer = SilencerSettings::new(req.mode, phase, intensity);
        Ok(())
    }

    fn config_foci_pattern(&mut self, payload: &[u8]) -> Result<(), ErrorKind> {
        let (req, _) = parse::<ConfigFociPatternRequest>(payload)?;
        if req.num_foci == 0 || req.num_foci > MAX_FOCI {
            return Err(ErrorKind::InvalidFociCount);
        }
        if req.coord_shift > MAX_COORD_SHIFT {
            return Err(ErrorKind::InvalidCoordShift);
        }
        if req.sound_speed.get() == 0 {
            return Err(ErrorKind::InvalidSoundSpeed);
        }
        self.foci = Some(FociConfig {
            num_foci: req.num_foci,
            coord_shift: req.coord_shift,
            sound_speed: req.sound_speed.get(),
        });
        Ok(())
    }

    fn config_foci_transducers(&mut self, payload: &[u8]) -> Result<(), ErrorKind> {
        let (words, _) = payload.as_chunks::<{ size_of::<FocusWord>() }>();
        if words.len() < CHANNELS {
            return Err(ErrorKind::InvalidPacketSize);
        }
        let mut positions = [Position::default(); CHANNELS];
        for (position, bytes) in positions.iter_mut().zip(words) {
            *position = Position::from(FocusWord::read(bytes));
        }
        self.positions = Some(positions);
        Ok(())
    }

    fn write_pattern_foci(&mut self, payload: &[u8]) -> Result<(), ErrorKind> {
        let (req, data) = parse::<WritePatternFociRequest>(payload)?;
        let (Some(config), Some(positions)) = (self.foci, self.positions) else {
            return Err(ErrorKind::FociNotConfigured);
        };
        let (index, count) = (usize::from(req.index.get()), usize::from(req.count));
        if count == 0 || index + count > SAMPLES {
            return Err(ErrorKind::InvalidSampleIndex);
        }
        let sample_len = size_of::<FocusWord>() * usize::from(config.num_foci);
        if data.len() != sample_len * count {
            return Err(ErrorKind::InvalidPacketSize);
        }
        let base = sample_slot(req.bank.as_u8(), req.index.get());
        for (slot, foci) in data.chunks_exact(sample_len).take(count).enumerate() {
            let (phases, intensity) = expand_foci(&positions, config, foci);
            self.pattern_phases[base + slot] = phases;
            self.pattern_intensities[base + slot] = [intensity; CHANNELS];
        }
        Ok(())
    }

    fn own<'a>(&self, lane: &'a [u8]) -> &'a [u8] {
        let start = usize::from(self.block_id - 1) * CHANNELS;
        &lane[start..start + CHANNELS]
    }
}

pub(crate) fn parse<T: TryFromBytes + KnownLayout + Immutable>(
    payload: &[u8],
) -> Result<(T, &[u8]), ErrorKind> {
    T::try_read_from_prefix(payload).map_err(|e| match e {
        zerocopy::TryReadError::Validity(_) => ErrorKind::InvalidBank,
        _ => ErrorKind::InvalidPacketSize,
    })
}

fn bank_change(bank: u8, transition_mode: u8) -> Result<BankChange, ErrorKind> {
    let transition_mode =
        TransitionMode::from_wire(transition_mode).ok_or(ErrorKind::InvalidTransitionMode)?;
    Ok(BankChange {
        bank,
        transition_mode,
    })
}

fn sample_target(bank: u8, index: u16) -> Result<usize, ErrorKind> {
    if index >= PATTERN_MAX_SAMPLES {
        return Err(ErrorKind::InvalidSampleIndex);
    }
    Ok(sample_slot(bank, index))
}

fn buffer_write(payload: &[u8], capacity: usize) -> Result<(usize, &[u8]), ErrorKind> {
    let (offset, data) = parse::<U32>(payload)?;
    let offset = offset.get() as usize;
    if offset + data.len() > capacity {
        return Err(ErrorKind::InvalidBufferOffset);
    }
    Ok((offset, data))
}

fn usage_after(usage: u8, change: BankChange, configs: &[PlaybackConfig; NUM_BANKS]) -> u8 {
    let target = 1 << change.bank;
    if change.transition_mode == TransitionMode::Ext {
        0b11
    } else if configs[change.bank as usize].loop_behavior.to_wire() != 0 {
        usage | target
    } else {
        target
    }
}

fn check_strict(
    completion: Option<Completion>,
    pattern: (&[PlaybackConfig; NUM_BANKS], u8),
    modulation: (&[PlaybackConfig; NUM_BANKS], u8),
) -> Result<(), ErrorKind> {
    let Some(completion) = completion else {
        return Ok(());
    };
    let faster = |(configs, usage): (&[PlaybackConfig; NUM_BANKS], u8), steps: u16| {
        (0..NUM_BANKS).any(|bank| {
            usage & (1 << bank) != 0 && configs[bank].divider != 0 && configs[bank].divider < steps
        })
    };
    if faster(pattern, completion.phase.max(completion.intensity))
        || faster(modulation, completion.intensity)
    {
        return Err(ErrorKind::InvalidSilencerSetting);
    }
    Ok(())
}

#[derive(Clone, Copy)]
pub(super) struct Completion {
    phase: u16,
    intensity: u16,
}

#[cfg(test)]
mod tests {
    use tixel_protocol::{PACKED_INTENSITY_STEP, pack_emission};
    use zerocopy::IntoBytes;

    use super::*;
    use crate::block::{Drive, PWE_TABLE_DEFAULT};
    use tixel_protocol::PatternBank;

    fn lane_write(bank: u8, index: u16, value: u8) -> Vec<u8> {
        let header = WritePatternComponentRequest {
            bank: PatternBank::B0,
            reserved: 0,
            index: index.into(),
        };
        let mut out = [header.as_bytes(), &[value; PATTERN_DATA_SIZE]].concat();
        out[0] = bank;
        out
    }

    fn fused(phase: u8, intensity: u8) -> Vec<u8> {
        let header = WritePatternFusedRequest {
            bank: PatternBank::B1,
            transition_mode: TransitionMode::Immediate.to_wire(),
        };
        [
            header.as_bytes(),
            &[phase; PATTERN_DATA_SIZE],
            &[intensity; PATTERN_DATA_SIZE],
        ]
        .concat()
    }

    fn silencer(mode: u8, flags: u8, phase: u16, intensity: u16) -> Vec<u8> {
        ConfigSilencerRequest {
            mode,
            flags,
            phase_value: phase.into(),
            intensity_value: intensity.into(),
        }
        .as_bytes()
        .to_vec()
    }

    #[test]
    fn a_fused_write_drives_the_transducers_through_the_silencer() {
        let mut block = Block::new(1);
        let disable = silencer(0, 0, 0xFF00, 0xFF00);
        assert_eq!(
            block.handle(Tag::ArrayConfigSilencer, &disable),
            ErrorKind::NoError
        );
        assert_eq!(
            block.handle(Tag::ArrayWritePatternFused, &fused(64, 255)),
            ErrorKind::NoError
        );
        block.tick();
        assert!(block.output().iter().all(|d| *d
            == Drive {
                phase: 64,
                pulse_width: 128
            }));
    }

    #[test]
    fn writes_outside_the_buffer_are_rejected() {
        let mut block = Block::new(1);
        assert_eq!(
            block.handle(Tag::ArrayWritePatternPhase, &lane_write(2, 0, 0)),
            ErrorKind::InvalidBank
        );
        assert_eq!(
            block.handle(Tag::ArrayWritePatternPhase, &lane_write(0, 1024, 0)),
            ErrorKind::InvalidSampleIndex
        );
        assert_eq!(
            block.handle(Tag::ArrayWritePatternPhase, &[0, 0]),
            ErrorKind::InvalidPacketSize
        );
        let pwe = [U32::new(250).as_bytes(), &[0u8; 7]].concat();
        assert_eq!(
            block.handle(Tag::ArrayWritePulseWidthBuf, &pwe),
            ErrorKind::InvalidBufferOffset
        );
        let pwe = [U32::new(0).as_bytes(), &[129u8]].concat();
        assert_eq!(
            block.handle(Tag::ArrayWritePulseWidthBuf, &pwe),
            ErrorKind::InvalidPulseWidth
        );
    }

    #[test]
    fn a_strict_silencer_rejects_a_pattern_faster_than_its_completion() {
        let mut block = Block::new(1);
        let strict = silencer(1, SILENCER_FLAG_STRICT_MODE, 40, 10);
        assert_eq!(
            block.handle(Tag::ArrayConfigSilencer, &strict),
            ErrorKind::NoError
        );
        let config = ConfigPatternRequest {
            bank: PatternBank::B0,
            reserved: 0,
            divider: 20.into(),
            size: 2.into(),
            rep: 0.into(),
        };
        assert_eq!(
            block.handle(Tag::ArrayConfigPattern, config.as_bytes()),
            ErrorKind::InvalidSilencerSetting
        );
        let config = ConfigPatternRequest {
            bank: PatternBank::B1,
            ..config
        };
        assert_eq!(
            block.handle(Tag::ArrayConfigPattern, config.as_bytes()),
            ErrorKind::NoError
        );
        let change = ChangePatternBankRequest {
            bank: PatternBank::B1,
            transition_mode: 0,
        };
        assert_eq!(
            block.handle(Tag::ArrayChangePatternBank, change.as_bytes()),
            ErrorKind::InvalidSilencerSetting
        );
    }

    #[test]
    fn the_mask_and_correction_apply_before_the_silencer() {
        let mut block = Block::new(2);
        block.handle(Tag::ArrayConfigSilencer, &silencer(0, 0, 0xFF00, 0xFF00));
        let mut mask = vec![0xFFu8; OUTPUT_MASK_LANE_SIZE];
        mask[OUTPUT_MASK_BLOCK_SIZE..2 * OUTPUT_MASK_BLOCK_SIZE]
            .copy_from_slice(&0x3FFEu16.to_le_bytes());
        block.handle(Tag::ArrayWriteOutputMask, &mask);
        let mut correction = vec![0u8; PATTERN_DATA_SIZE];
        correction[CHANNELS..2 * CHANNELS].fill(10);
        block.handle(Tag::ArrayWritePhaseCorrection, &correction);
        let packed = pack_emission(Phase(0), Intensity(255));
        let header = WritePatternComponentRequest {
            bank: PatternBank::B1,
            reserved: 0,
            index: 0.into(),
        };
        let packed = [header.as_bytes(), &[packed; PATTERN_DATA_SIZE]].concat();
        assert_eq!(
            block.handle(Tag::ArrayWritePatternPacked, &packed),
            ErrorKind::NoError
        );
        assert_eq!(PACKED_INTENSITY_STEP * 3, 255);
        let change = ChangePatternBankRequest {
            bank: PatternBank::B1,
            transition_mode: 0,
        };
        block.handle(Tag::ArrayChangePatternBank, change.as_bytes());
        block.tick();
        assert_eq!(
            block.output()[..2],
            [
                Drive {
                    phase: 10,
                    pulse_width: PWE_TABLE_DEFAULT[0]
                },
                Drive {
                    phase: 10,
                    pulse_width: PWE_TABLE_DEFAULT[255]
                }
            ]
        );
    }

    #[test]
    fn a_strict_silencer_rejects_a_modulation_faster_than_its_intensity_completion() {
        let mut block = Block::new(1);
        let strict = silencer(1, SILENCER_FLAG_STRICT_MODE, 40, 10);
        assert_eq!(
            block.handle(Tag::ArrayConfigSilencer, &strict),
            ErrorKind::NoError
        );
        let config = tixel_protocol::ConfigModulationRequest {
            bank: tixel_protocol::ModulationBank::B0,
            reserved: 0,
            size: 2.into(),
            divider: 9.into(),
            rep: 0.into(),
        };
        assert_eq!(
            block.handle(Tag::ArrayConfigModulation, config.as_bytes()),
            ErrorKind::InvalidSilencerSetting
        );
        let config = tixel_protocol::ConfigModulationRequest {
            divider: 10.into(),
            ..config
        };
        assert_eq!(
            block.handle(Tag::ArrayConfigModulation, config.as_bytes()),
            ErrorKind::NoError
        );
    }

    #[test]
    fn the_silencer_ramps_a_modulation_step_linearly() {
        const STEPS: u16 = 10;
        let mut block = Block::new(1);
        block.handle(
            Tag::ArrayConfigSilencer,
            &silencer(SILENCER_MODE_FIXED_COMPLETION_TIME, 0, 1, STEPS),
        );
        assert_eq!(
            block.handle(Tag::ArrayWritePatternFused, &fused(0x80, 255)),
            ErrorKind::NoError
        );
        let table = [U32::new(0).as_bytes(), &[0xFF, 0x00]].concat();
        block.handle(Tag::ArrayWriteModulationBuf, &table);
        let config = tixel_protocol::ConfigModulationRequest {
            bank: tixel_protocol::ModulationBank::B0,
            reserved: 0,
            size: 2.into(),
            divider: 20.into(),
            rep: 0.into(),
        };
        assert_eq!(
            block.handle(Tag::ArrayConfigModulation, config.as_bytes()),
            ErrorKind::NoError
        );

        let step = 0xFF00 / u32::from(STEPS);
        for wave in 0..40u32 {
            block.tick();
            let level = if wave < 20 {
                step * (wave + 1).min(u32::from(STEPS))
            } else {
                0xFF00 - step * (wave - 19).min(u32::from(STEPS))
            };
            assert_eq!(
                block.output()[0].pulse_width,
                PWE_TABLE_DEFAULT[(level >> 8) as usize],
                "wave {wave}"
            );
        }
    }

    #[test]
    fn an_unwritten_modulation_bank_passes_the_pattern_through() {
        let mut block = Block::new(1);
        block.handle(Tag::ArrayConfigSilencer, &silencer(0, 0, 0xFF00, 0xFF00));
        block.handle(Tag::ArrayWritePatternFused, &fused(64, 255));
        let config = ConfigModulationRequest {
            bank: tixel_protocol::ModulationBank::B1,
            reserved: 0,
            size: 1.into(),
            divider: 0.into(),
            rep: 0.into(),
        };
        assert_eq!(
            block.handle(Tag::ArrayConfigModulation, config.as_bytes()),
            ErrorKind::NoError
        );
        let change = ChangeModulationBankRequest {
            bank: tixel_protocol::ModulationBank::B1,
            transition_mode: TransitionMode::Immediate.to_wire(),
        };
        assert_eq!(
            block.handle(Tag::ArrayChangeModulationBank, change.as_bytes()),
            ErrorKind::NoError
        );
        block.tick();
        assert_eq!(block.modulation_position(), (1, 0));
        assert_eq!(block.output()[0].pulse_width, PWE_TABLE_DEFAULT[255]);
    }

    #[test]
    fn a_foci_write_must_carry_exactly_count_samples() {
        let mut block = Block::new(1);
        let foci = ConfigFociPatternRequest {
            num_foci: 1,
            coord_shift: 0,
            sound_speed: 1.into(),
        };
        assert_eq!(
            block.handle(Tag::ArrayConfigFociPattern, foci.as_bytes()),
            ErrorKind::NoError
        );
        assert_eq!(
            block.handle(
                Tag::ArrayConfigFociTransducers,
                &[0; CHANNELS * size_of::<FocusWord>()]
            ),
            ErrorKind::NoError
        );
        let header = WritePatternFociRequest {
            bank: PatternBank::B0,
            count: 1,
            index: 0.into(),
        };
        let word = [0u8; size_of::<FocusWord>()];
        for (words, expected) in [
            (1, ErrorKind::NoError),
            (0, ErrorKind::InvalidPacketSize),
            (2, ErrorKind::InvalidPacketSize),
        ] {
            let payload = [header.as_bytes(), &word.repeat(words)].concat();
            assert_eq!(
                block.handle(Tag::ArrayWritePatternFoci, &payload),
                expected,
                "{words} words"
            );
        }
    }

    #[test]
    fn restoring_a_correction_that_was_never_stored_fails() {
        let mut block = Block::new(1);
        assert_eq!(
            block.handle(Tag::ArrayRestorePhaseCorrection, &[]),
            ErrorKind::PhaseCorrectionNotStored
        );
        block.handle(Tag::ArrayStorePhaseCorrection, &[]);
        assert_eq!(
            block.handle(Tag::ArrayRestorePhaseCorrection, &[]),
            ErrorKind::NoError
        );
    }
}
