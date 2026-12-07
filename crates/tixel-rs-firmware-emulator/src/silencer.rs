use tixel_protocol::{
    SILENCER_DEFAULT_COMPLETION_STEPS_INTENSITY, SILENCER_DEFAULT_COMPLETION_STEPS_PHASE,
    SILENCER_DEFAULT_MODE, SILENCER_MODE_FIXED_UPDATE_RATE,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SilencerMode {
    FixedUpdateRate,
    FixedCompletionTime,
}

impl SilencerMode {
    #[must_use]
    pub const fn from_wire(raw: u8) -> Self {
        if raw == SILENCER_MODE_FIXED_UPDATE_RATE {
            Self::FixedUpdateRate
        } else {
            Self::FixedCompletionTime
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SilencerSetting {
    pub mode: SilencerMode,
    pub value: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SilencerSettings {
    pub phase: SilencerSetting,
    pub intensity: SilencerSetting,
}

impl SilencerSettings {
    pub const DEFAULT: Self = Self::new(
        SILENCER_DEFAULT_MODE,
        SILENCER_DEFAULT_COMPLETION_STEPS_PHASE,
        SILENCER_DEFAULT_COMPLETION_STEPS_INTENSITY,
    );

    #[must_use]
    pub const fn new(mode: u8, phase: u16, intensity: u16) -> Self {
        let mode = SilencerMode::from_wire(mode);
        Self {
            phase: SilencerSetting { mode, value: phase },
            intensity: SilencerSetting {
                mode,
                value: intensity,
            },
        }
    }
}

const fn wrap_phase(distance: i32) -> i32 {
    if distance > 32768 {
        distance - 65536
    } else if distance < -32768 {
        distance + 65536
    } else {
        distance
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Silencer<const IS_PHASE: bool> {
    current: i32,
    target: u8,
    step_quo: u16,
    step_rem: u16,
    value_mem: u16,
}

pub type PhaseSilencer = Silencer<true>;
pub type IntensitySilencer = Silencer<false>;

impl<const IS_PHASE: bool> Silencer<IS_PHASE> {
    #[must_use]
    pub const fn new(initial: u8) -> Self {
        Self {
            current: (initial as i32) << 8,
            target: initial,
            step_quo: 0,
            step_rem: 0,
            value_mem: 0,
        }
    }

    #[must_use]
    pub const fn current(&self) -> i32 {
        self.current
    }

    fn distance_to(&self, target: u8) -> i32 {
        let distance = (i32::from(target) << 8) - self.current;
        if IS_PHASE {
            wrap_phase(distance)
        } else {
            distance
        }
    }

    pub fn force(&mut self, target: u8) -> u8 {
        *self = Self::new(target);
        target
    }

    pub fn apply(&mut self, target: u8, setting: SilencerSetting) -> u8 {
        let retargeted = self.target != target;
        self.target = target;
        let distance = self.distance_to(target);
        let rate = match setting.mode {
            SilencerMode::FixedUpdateRate => {
                self.value_mem = 0;
                self.step_rem = 0;
                i32::from(setting.value)
            }
            SilencerMode::FixedCompletionTime => {
                if retargeted || setting.value != self.value_mem {
                    self.value_mem = setting.value;
                    let span = distance.unsigned_abs() as u16;
                    self.step_quo = span / setting.value;
                    self.step_rem = span % setting.value;
                }
                let boost = u16::from(self.step_rem > 0);
                self.step_rem -= boost;
                i32::from(self.step_quo + boost)
            }
        };
        self.current += distance.clamp(-rate, rate);
        if IS_PHASE {
            self.current &= 0xFFFF;
        }
        (self.current >> 8) as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn completion(steps: u16) -> SilencerSetting {
        SilencerSetting {
            mode: SilencerMode::FixedCompletionTime,
            value: steps,
        }
    }

    fn run<const P: bool>(
        silencer: &mut Silencer<P>,
        target: u8,
        setting: SilencerSetting,
        waves: usize,
    ) -> Vec<u8> {
        (0..waves)
            .map(|_| silencer.apply(target, setting))
            .collect()
    }

    #[test]
    fn a_fixed_completion_time_reaches_the_target_in_exactly_that_many_waves() {
        let mut silencer = IntensitySilencer::new(0);
        let out = run(&mut silencer, 255, completion(10), 10);
        assert_ne!(out[8], 255);
        assert_eq!(out[9], 255);
        assert_eq!(silencer.current(), 255 << 8);
    }

    #[test]
    fn a_distance_shorter_than_the_steps_moves_one_unit_per_wave() {
        let mut silencer = IntensitySilencer::new(0);
        let setting = completion(1000);
        run(&mut silencer, 1, setting, 255);
        assert_eq!(silencer.current(), 255);
        silencer.apply(1, setting);
        assert_eq!(silencer.current(), 256);
    }

    #[test]
    fn the_phase_takes_the_short_way_around() {
        let mut silencer = PhaseSilencer::new(250);
        let out = run(&mut silencer, 4, completion(10), 10);
        assert!(out[..9].iter().all(|&p| p >= 250 || p <= 4));
        assert_eq!(out[9], 4);
    }

    #[test]
    fn a_fixed_update_rate_steps_by_a_constant() {
        let mut silencer = IntensitySilencer::new(0);
        let setting = SilencerSetting {
            mode: SilencerMode::FixedUpdateRate,
            value: 256,
        };
        assert_eq!(run(&mut silencer, 3, setting, 4), vec![1, 2, 3, 3]);
    }
}
