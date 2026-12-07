#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss
)]

use crate::raw::RawFrame;
use crate::record::{
    DRIVE_VOLTAGE, Record, TransducerRecord, ULTRASOUND_PERIOD_COUNT, output_frame,
};

const SLOTS: i64 = ULTRASOUND_PERIOD_COUNT as i64;

pub(crate) struct DriveVoltage<'a> {
    record: &'a TransducerRecord,
    placed: usize,
    emitted: usize,
    last_rise: i64,
    levels: Vec<bool>,
}

impl<'a> DriveVoltage<'a> {
    pub(crate) fn new(record: &'a TransducerRecord) -> Self {
        Self {
            record,
            placed: 0,
            emitted: 0,
            last_rise: i64::MIN / 2,
            levels: vec![false; 3 * ULTRASOUND_PERIOD_COUNT],
        }
    }

    fn place(&mut self, wave: usize) {
        let width = i64::from(self.record.pulse_width[wave]);
        let rise =
            i64::from(self.record.phase[wave].wrapping_sub(self.record.pulse_width[wave] >> 1));
        let origin = self.emitted as i64 * SLOTS;
        let base = wave as i64 * SLOTS + rise;
        for candidate in [base - SLOTS, base] {
            if candidate - self.last_rise <= SLOTS / 2 {
                continue;
            }
            self.last_rise = candidate;
            for slot in candidate.max(origin)..candidate + width {
                self.levels[(slot - origin) as usize] = true;
            }
        }
    }

    pub(crate) fn next_wave(&mut self) -> Option<Vec<f32>> {
        let waves = self.record.pulse_width.len();
        if self.emitted >= waves {
            return None;
        }
        while self.placed <= self.emitted + 1 && self.placed < waves {
            self.place(self.placed);
            self.placed += 1;
        }
        let out = self
            .levels
            .drain(..ULTRASOUND_PERIOD_COUNT)
            .map(|high| if high { DRIVE_VOLTAGE } else { 0.0 })
            .collect();
        self.levels.resize(3 * ULTRASOUND_PERIOD_COUNT, false);
        self.emitted += 1;
        Some(out)
    }
}

impl TransducerRecord {
    pub(crate) fn output_voltage(&self) -> Vec<f32> {
        let mut voltage = DriveVoltage::new(self);
        std::iter::from_fn(|| voltage.next_wave())
            .flatten()
            .collect()
    }
}

impl Record {
    #[must_use]
    pub fn output_voltage(&self) -> RawFrame {
        let per_tr: Vec<Vec<f32>> = self
            .records
            .iter()
            .map(TransducerRecord::output_voltage)
            .collect();
        output_frame("voltage[V]", &per_tr)
    }
}

#[cfg(test)]
mod tests {
    use tixel_rs::geometry::Point3;

    use crate::record::TransducerRecord;

    fn voltage(pulse_width: &[u8], phase: &[u8]) -> Vec<bool> {
        TransducerRecord {
            pulse_width: pulse_width.to_vec(),
            phase: phase.to_vec(),
            position: Point3::origin(),
        }
        .output_voltage()
        .into_iter()
        .map(|v| v > 0.0)
        .collect()
    }

    fn high_slots(levels: &[bool]) -> Vec<usize> {
        levels
            .iter()
            .enumerate()
            .filter_map(|(i, &h)| h.then_some(i))
            .collect()
    }

    #[test]
    fn the_pulse_is_centered_on_the_phase() {
        let v = voltage(&[128], &[128]);
        assert_eq!(v.len(), 256);
        assert_eq!(high_slots(&v), (64..192).collect::<Vec<_>>());
    }

    #[test]
    fn a_pulse_that_runs_past_the_wave_end_carries_into_the_next_wave() {
        let v = voltage(&[128, 128], &[0, 0]);
        assert_eq!(v.len(), 512);
        assert_eq!(
            high_slots(&v),
            (0..64).chain(192..320).chain(448..512).collect::<Vec<_>>()
        );
    }

    #[test]
    fn zero_width_is_silent() {
        assert!(voltage(&[0, 0], &[10, 200]).iter().all(|&h| !h));
    }

    #[test]
    fn a_rise_within_half_a_period_of_the_last_one_is_dropped() {
        let v = voltage(&[64, 64], &[0, 128]);
        assert_eq!(high_slots(&v), (0..32).chain(224..288).collect::<Vec<_>>());
    }

    #[test]
    fn an_earlier_phase_in_the_next_wave_is_emitted_in_the_previous_wave() {
        let v = voltage(&[64, 64], &[42, 232]);
        assert_eq!(
            high_slots(&v),
            (10..74).chain(200..264).chain(456..512).collect::<Vec<_>>()
        );
    }
}
