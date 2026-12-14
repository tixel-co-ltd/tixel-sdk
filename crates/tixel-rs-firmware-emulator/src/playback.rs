use tixel_protocol::{LoopBehavior, NUM_PATTERN_BANKS, TransitionMode};

pub const NUM_BANKS: usize = NUM_PATTERN_BANKS as usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaybackConfig {
    pub divider: u16,
    pub size: u16,
    pub loop_behavior: LoopBehavior,
}

impl PlaybackConfig {
    pub const STATIC: Self = Self {
        divider: 0,
        size: 1,
        loop_behavior: LoopBehavior::Infinite,
    };

    #[must_use]
    pub const fn new(divider: u16, size: u16, rep: u16) -> Self {
        Self {
            divider,
            size,
            loop_behavior: LoopBehavior::from_wire(rep),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BankChange {
    pub bank: u8,
    pub transition_mode: TransitionMode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PatternPlayback {
    bank: u8,
    pending: Option<BankChange>,
    counter: u16,
    index: u16,
    lap: u16,
    stopped: bool,
    ext: Option<u8>,
}

impl Default for PatternPlayback {
    fn default() -> Self {
        Self::new()
    }
}

impl PatternPlayback {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bank: 0,
            pending: None,
            counter: 0,
            index: 0,
            lap: 0,
            stopped: false,
            ext: None,
        }
    }

    pub fn request(&mut self, change: BankChange) {
        self.pending = Some(change);
    }

    pub fn realign(&mut self) {
        if let Some(origin) = self.ext {
            self.bank = origin;
        }
        self.counter = 0;
        self.index = 0;
        self.lap = 0;
        self.stopped = false;
    }

    pub fn next(&mut self, configs: &[PlaybackConfig; NUM_BANKS]) -> (u8, u16) {
        if let Some(change) = self.pending {
            match change.transition_mode {
                TransitionMode::Immediate => {
                    *self = Self {
                        bank: change.bank,
                        ..Self::new()
                    };
                }
                TransitionMode::Ext
                    if matches!(
                        configs[change.bank as usize].loop_behavior,
                        LoopBehavior::Infinite
                    ) =>
                {
                    *self = Self {
                        bank: change.bank,
                        ..Self::new()
                    };
                    self.ext = Some(change.bank);
                }
                _ => {}
            }
        }
        let cfg = configs[self.bank as usize];
        self.index = self.index.min(cfg.size - 1);
        if cfg.divider != 0 {
            self.counter = self.counter.min(cfg.divider - 1);
        }

        if let Some(change) = self.pending
            && (self.index == 0 || self.stopped)
        {
            *self = Self {
                bank: change.bank,
                ..Self::new()
            };
        }
        let used = (self.bank, self.index);
        let cfg = configs[self.bank as usize];
        if cfg.divider == 0 || self.stopped {
            return used;
        }
        self.counter += 1;
        if self.counter < cfg.divider {
            return used;
        }
        self.counter = 0;
        if self.index + 1 < cfg.size {
            self.index += 1;
            return used;
        }
        self.lap = self.lap.saturating_add(1);
        if self.ext.is_some() {
            self.bank ^= 1;
            self.index = 0;
            self.lap = 0;
        } else if let LoopBehavior::Finite(laps) = cfg.loop_behavior
            && self.lap >= laps.get()
        {
            self.stopped = true;
        } else {
            self.index = 0;
        }
        used
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PendingStart {
    bank: u8,
    wait: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModulationPlayback {
    configs: [PlaybackConfig; NUM_BANKS],
    bank: u8,
    counter: u32,
    index: u32,
    loops: u16,
    stopped: bool,
    requested: Option<BankChange>,
    pending: Option<PendingStart>,
    ext: Option<u8>,
}

impl Default for ModulationPlayback {
    fn default() -> Self {
        Self::new()
    }
}

impl ModulationPlayback {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            configs: [PlaybackConfig::STATIC; NUM_BANKS],
            bank: 0,
            counter: 0,
            index: 0,
            loops: 0,
            stopped: false,
            requested: None,
            pending: None,
            ext: None,
        }
    }

    pub fn request(&mut self, change: BankChange) {
        self.requested = Some(change);
    }

    pub fn realign(&mut self) {
        if let Some(origin) = self.ext {
            self.bank = origin;
        }
        self.counter = 0;
        self.index = 0;
        self.loops = 0;
        self.stopped = false;
        self.rearm(0);
    }

    pub fn next(&mut self, configs: &[PlaybackConfig; NUM_BANKS], wave_count: u32) -> (u8, u16) {
        if *configs != self.configs {
            let active_changed = configs[self.bank as usize] != self.configs[self.bank as usize];
            self.configs = *configs;
            if active_changed {
                if self.stopped {
                    self.index = u32::from(self.configs[self.bank as usize].size) - 1;
                } else {
                    self.seek(wave_count);
                }
            }
            self.rearm(wave_count);
        }
        if let Some(change) = self.requested.take() {
            self.switch(change.bank, wave_count);
            if change.transition_mode == TransitionMode::Ext && self.pending.is_none() {
                self.ext = Some(change.bank);
            }
        }

        if let Some(pending) = self.pending
            && pending.wait == 0
        {
            self.start(pending.bank);
        }
        let used = (self.bank, self.index as u16);
        if let Some(pending) = &mut self.pending {
            pending.wait -= 1;
        }
        let config = self.configs[self.bank as usize];
        if config.divider == 0 || self.stopped {
            return used;
        }
        self.counter += 1;
        if self.counter == u32::from(config.divider) {
            self.counter = 0;
            if self.next_sample(config) && self.ext.is_some() {
                self.bank ^= 1;
                self.loops = 0;
                self.seek(wave_count.wrapping_add(1));
            }
        }
        used
    }

    fn switch(&mut self, bank: u8, wave_count: u32) {
        self.pending = None;
        let config = self.configs[bank as usize];
        if config.divider != 0 && !matches!(config.loop_behavior, LoopBehavior::Infinite) {
            let period = u32::from(config.divider) * u32::from(config.size);
            self.pending = Some(PendingStart {
                bank,
                wait: (period - wave_count % period) % period,
            });
        } else {
            self.start(bank);
            self.seek(wave_count);
        }
    }

    fn rearm(&mut self, wave_count: u32) {
        if let Some(pending) = self.pending {
            self.switch(pending.bank, wave_count);
        }
    }

    fn start(&mut self, bank: u8) {
        self.pending = None;
        self.ext = None;
        self.bank = bank;
        self.counter = 0;
        self.index = 0;
        self.loops = 0;
        self.stopped = false;
    }

    fn next_sample(&mut self, config: PlaybackConfig) -> bool {
        if self.index + 1 < u32::from(config.size) {
            self.index += 1;
            return false;
        }
        if let LoopBehavior::Finite(laps) = config.loop_behavior
            && self.ext.is_none()
            && self.loops.saturating_add(1) >= laps.get()
        {
            self.stopped = true;
            self.loops = laps.get();
            self.counter = 0;
            self.index = u32::from(config.size) - 1;
            return false;
        }
        self.loops = self.loops.saturating_add(1);
        self.index = 0;
        true
    }

    fn seek(&mut self, wave_count: u32) {
        let config = self.configs[self.bank as usize];
        let size = u32::from(config.size);
        if config.divider == 0 {
            self.counter = 0;
            self.index %= size;
            return;
        }
        let divider = u32::from(config.divider);
        self.counter = wave_count % divider;
        self.index = (wave_count / divider) % size;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(bank: u8, transition_mode: TransitionMode) -> BankChange {
        BankChange {
            bank,
            transition_mode,
        }
    }

    #[test]
    fn a_pattern_advances_one_sample_per_divider_waves_and_wraps() {
        let configs = [PlaybackConfig::new(2, 3, 0), PlaybackConfig::STATIC];
        let mut playback = PatternPlayback::new();
        let indices: Vec<u16> = (0..8).map(|_| playback.next(&configs).1).collect();
        assert_eq!(indices, vec![0, 0, 1, 1, 2, 2, 0, 0]);
    }

    #[test]
    fn a_finite_pattern_holds_its_last_sample() {
        let configs = [PlaybackConfig::new(1, 2, 1), PlaybackConfig::STATIC];
        let mut playback = PatternPlayback::new();
        let indices: Vec<u16> = (0..5).map(|_| playback.next(&configs).1).collect();
        assert_eq!(indices, vec![0, 1, 1, 1, 1]);
    }

    #[test]
    fn a_sync_idx_switch_waits_for_index_zero() {
        let configs = [PlaybackConfig::new(1, 3, 0), PlaybackConfig::STATIC];
        let mut playback = PatternPlayback::new();
        playback.next(&configs);
        playback.request(change(1, TransitionMode::SyncIdx));
        let used: Vec<(u8, u16)> = (0..3).map(|_| playback.next(&configs)).collect();
        assert_eq!(used, vec![(0, 1), (0, 2), (1, 0)]);
    }

    #[test]
    fn an_ext_switch_flips_banks_at_every_wrap() {
        let configs = [PlaybackConfig::new(1, 2, 0), PlaybackConfig::new(1, 2, 0)];
        let mut playback = PatternPlayback::new();
        playback.request(change(1, TransitionMode::Ext));
        let banks: Vec<u8> = (0..6).map(|_| playback.next(&configs).0).collect();
        assert_eq!(banks, vec![1, 1, 0, 0, 1, 1]);
    }

    #[test]
    fn modulation_follows_the_wave_count_closed_form() {
        let configs = [PlaybackConfig::new(2, 3, 0), PlaybackConfig::STATIC];
        let mut playback = ModulationPlayback::new();
        let indices: Vec<u16> = (0..8).map(|w| playback.next(&configs, w).1).collect();
        assert_eq!(indices, vec![0, 0, 1, 1, 2, 2, 0, 0]);
    }

    #[test]
    fn a_finite_modulation_bank_starts_on_its_period_boundary() {
        let configs = [PlaybackConfig::new(1, 4, 0), PlaybackConfig::new(1, 2, 1)];
        let mut playback = ModulationPlayback::new();
        playback.next(&configs, 0);
        playback.request(change(1, TransitionMode::Immediate));
        let used: Vec<(u8, u16)> = (1..6).map(|w| playback.next(&configs, w)).collect();
        assert_eq!(used, vec![(0, 1), (1, 0), (1, 1), (1, 1), (1, 1)]);
    }
}
