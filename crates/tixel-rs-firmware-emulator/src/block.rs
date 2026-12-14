pub(crate) mod command;

use std::f64::consts::PI;
use std::sync::LazyLock;

use tixel_protocol::{
    Intensity, MOD_BUF_SIZE, PATTERN_DIVIDER_SILENCED_MIN, PATTERN_MAX_SAMPLES, PWE_TABLE_SIZE,
    Phase, TRANSDUCERS_PER_BLOCK, TransitionMode,
};
use tixel_rs::value::PULSE_WIDTH_PERIOD;

use crate::foci::{FociConfig, Position};
use crate::playback::{BankChange, ModulationPlayback, NUM_BANKS, PatternPlayback, PlaybackConfig};
use crate::silencer::{IntensitySilencer, PhaseSilencer, SilencerSettings};
use command::Completion;

const SAMPLES: usize = PATTERN_MAX_SAMPLES as usize;
const CHANNELS: usize = TRANSDUCERS_PER_BLOCK;

fn sample_slot(bank: u8, index: u16) -> usize {
    usize::from(bank) * SAMPLES + usize::from(index)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Drive {
    pub phase: u8,
    pub pulse_width: u8,
}

#[derive(Clone)]
pub struct Block {
    block_id: u8,
    pattern_phases: Vec<[Phase; CHANNELS]>,
    pattern_intensities: Vec<[Intensity; CHANNELS]>,
    pattern_configs: [PlaybackConfig; NUM_BANKS],
    playback: PatternPlayback,
    modulation: Vec<u8>,
    modulation_configs: [PlaybackConfig; NUM_BANKS],
    modulation_playback: ModulationPlayback,
    silencer: SilencerSettings,
    strict: Option<Completion>,
    pattern_usage: u8,
    modulation_usage: u8,
    phase: [PhaseSilencer; CHANNELS],
    intensity: [IntensitySilencer; CHANNELS],
    pulse_width: [u8; PWE_TABLE_SIZE],
    mask: [bool; CHANNELS],
    correction: [u8; CHANNELS],
    stored_correction: Option<[u8; CHANNELS]>,
    foci: Option<FociConfig>,
    positions: Option<[Position; CHANNELS]>,
    wave_count: u32,
    pattern_position: (u8, u16),
    modulation_position: (u8, u16),
    output: [Drive; CHANNELS],
}

impl Block {
    #[must_use]
    pub fn new(block_id: u8) -> Self {
        let mut block = Self {
            block_id,
            pattern_phases: vec![[Phase::ZERO; CHANNELS]; NUM_BANKS * SAMPLES],
            pattern_intensities: vec![[Intensity::MIN; CHANNELS]; NUM_BANKS * SAMPLES],
            pattern_configs: [PlaybackConfig::STATIC; NUM_BANKS],
            playback: PatternPlayback::new(),
            modulation: vec![0xFF; NUM_BANKS * MOD_BUF_SIZE],
            modulation_configs: [PlaybackConfig::STATIC; NUM_BANKS],
            modulation_playback: ModulationPlayback::new(),
            silencer: SilencerSettings::DEFAULT,
            strict: None,
            pattern_usage: 1,
            modulation_usage: 1,
            phase: [PhaseSilencer::new(0); CHANNELS],
            intensity: [IntensitySilencer::new(0); CHANNELS],
            pulse_width: *PWE_TABLE_DEFAULT,
            mask: [true; CHANNELS],
            correction: [0; CHANNELS],
            stored_correction: None,
            foci: None,
            positions: None,
            wave_count: 0,
            pattern_position: (0, 0),
            modulation_position: (0, 0),
            output: [Drive::default(); CHANNELS],
        };
        block.clear();
        block
    }

    #[must_use]
    pub const fn block_id(&self) -> u8 {
        self.block_id
    }

    #[must_use]
    pub const fn wave_count(&self) -> u32 {
        self.wave_count
    }

    #[must_use]
    pub const fn output(&self) -> &[Drive; CHANNELS] {
        &self.output
    }

    #[must_use]
    pub const fn phase_correction(&self) -> &[u8; CHANNELS] {
        &self.correction
    }

    #[must_use]
    pub fn pattern_phases(&self, bank: u8, index: u16) -> &[Phase; CHANNELS] {
        &self.pattern_phases[sample_slot(bank, index)]
    }

    #[must_use]
    pub fn pattern_intensities(&self, bank: u8, index: u16) -> &[Intensity; CHANNELS] {
        &self.pattern_intensities[sample_slot(bank, index)]
    }

    #[must_use]
    pub const fn output_mask(&self) -> &[bool; CHANNELS] {
        &self.mask
    }

    #[must_use]
    pub const fn silencer(&self) -> SilencerSettings {
        self.silencer
    }

    #[must_use]
    pub const fn pattern_configs(&self) -> &[PlaybackConfig; NUM_BANKS] {
        &self.pattern_configs
    }

    #[must_use]
    pub const fn modulation_configs(&self) -> &[PlaybackConfig; NUM_BANKS] {
        &self.modulation_configs
    }

    #[must_use]
    pub const fn pattern_position(&self) -> (u8, u16) {
        self.pattern_position
    }

    #[must_use]
    pub const fn modulation_position(&self) -> (u8, u16) {
        self.modulation_position
    }

    #[must_use]
    pub fn modulation_buffer(&self, bank: u8) -> &[u8] {
        let size = usize::from(self.modulation_configs[usize::from(bank)].size);
        let start = usize::from(bank) * MOD_BUF_SIZE;
        &self.modulation[start..start + size]
    }

    #[must_use]
    pub fn unmodulated_output(&self) -> [Drive; CHANNELS] {
        let (bank, index) = self.pattern_position;
        let intensities = self.pattern_intensities(bank, index);
        std::array::from_fn(|ch| Drive {
            phase: self.output[ch].phase,
            pulse_width: self.pulse_width
                [usize::from(if self.mask[ch] { intensities[ch].0 } else { 0 })],
        })
    }

    pub(crate) fn power_cycle(&mut self) {
        let stored_correction = self.stored_correction;
        *self = Self::new(self.block_id);
        self.stored_correction = stored_correction;
    }

    pub(crate) fn clear(&mut self) {
        let immediate = |bank| BankChange {
            bank,
            transition_mode: TransitionMode::Immediate,
        };
        self.pattern_configs = [PlaybackConfig::STATIC; NUM_BANKS];
        for slot in [0, SAMPLES] {
            self.pattern_phases[slot] = [Phase::ZERO; CHANNELS];
            self.pattern_intensities[slot] = [Intensity::MIN; CHANNELS];
        }
        self.playback.request(immediate(0));
        self.modulation_configs = [PlaybackConfig::STATIC; NUM_BANKS];
        self.modulation[0] = 0xFF;
        self.modulation_playback.request(immediate(0));
        self.silencer = SilencerSettings::DEFAULT;
        self.strict = None;
        self.pattern_usage = 1;
        self.modulation_usage = 1;
        self.mask = [true; CHANNELS];
        self.pulse_width = *PWE_TABLE_DEFAULT;
        self.foci = None;
        self.positions = None;
    }

    pub(crate) fn realign(&mut self) {
        self.wave_count = 0;
        self.phase = [PhaseSilencer::new(0); CHANNELS];
        self.intensity = [IntensitySilencer::new(0); CHANNELS];
        self.playback.realign();
        self.modulation_playback.realign();
    }

    pub(crate) fn silence(&mut self) {
        self.output = [Drive::default(); CHANNELS];
    }

    pub(crate) fn tick(&mut self) {
        let (bank, index) = self.playback.next(&self.pattern_configs);
        let (mod_bank, mod_index) = self
            .modulation_playback
            .next(&self.modulation_configs, self.wave_count);
        let factor = self.modulation[usize::from(mod_bank) * MOD_BUF_SIZE + usize::from(mod_index)];
        let divider = self.pattern_configs[usize::from(bank)].divider;
        let transparent = (1..PATTERN_DIVIDER_SILENCED_MIN).contains(&divider);
        self.pattern_position = (bank, index);
        self.modulation_position = (mod_bank, mod_index);
        let slot = sample_slot(bank, index);
        let (phases, intensities) = (self.pattern_phases[slot], self.pattern_intensities[slot]);
        for ch in 0..CHANNELS {
            let phase = phases[ch].0.wrapping_add(self.correction[ch]);
            let intensity = mul_255(if self.mask[ch] { intensities[ch].0 } else { 0 }, factor);
            let (phase, intensity) = if transparent {
                (
                    self.phase[ch].force(phase),
                    self.intensity[ch].force(intensity),
                )
            } else {
                (
                    self.phase[ch].apply(phase, self.silencer.phase),
                    self.intensity[ch].apply(intensity, self.silencer.intensity),
                )
            };
            self.output[ch] = Drive {
                phase,
                pulse_width: self.pulse_width[usize::from(intensity)],
            };
        }
        self.wave_count = self.wave_count.wrapping_add(1);
    }
}

pub static PWE_TABLE_DEFAULT: LazyLock<[u8; PWE_TABLE_SIZE]> = LazyLock::new(|| {
    core::array::from_fn(|i| {
        ((i as f64 / 255.0).asin() / PI * f64::from(PULSE_WIDTH_PERIOD)).round() as u8
    })
});

#[must_use]
pub const fn mul_255(a: u8, b: u8) -> u8 {
    ((a as u32 * b as u32) / 255) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pulse_width_table_is_the_inverse_sine() {
        assert_eq!(PWE_TABLE_DEFAULT[0], 0);
        assert_eq!(PWE_TABLE_DEFAULT[255], 128);
        assert!(PWE_TABLE_DEFAULT.windows(2).all(|w| w[0] <= w[1]));
    }

    #[test]
    fn mul_255_is_the_floor_of_the_normalised_product() {
        assert_eq!(mul_255(255, 255), 255);
        assert_eq!(mul_255(255, 0), 0);
        assert_eq!(mul_255(128, 255), 128);
        assert_eq!(mul_255(254, 128), 127);
    }
}
