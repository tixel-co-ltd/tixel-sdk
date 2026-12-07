#![allow(clippy::unreadable_literal)]

use crate::output_voltage::DriveVoltage;
use crate::raw::RawFrame;
use crate::record::{Record, TS, TransducerRecord, output_frame};

struct T4010A1BVDModel {
    state: (f32, f32, f32),
    last_v: f32,
}

impl T4010A1BVDModel {
    const CS: f32 = 200e-9;
    const L: f32 = 80e-6;
    const R: f32 = 0.7;
    const CP: f32 = 2700e-9;
    const RD: f32 = 150e-3;
    const H: f32 = TS;
    const NORMALIZE: f32 = 0.076_585_34;

    fn f0(y: (f32, f32, f32)) -> f32 {
        y.1
    }

    fn f1(v: f32, y: (f32, f32, f32)) -> f32 {
        -y.0 / (Self::L * Self::CS)
            - (Self::R + Self::RD) / Self::L * y.1
            - Self::RD / Self::L * y.2
            + v / Self::L
    }

    fn f2(&self, v: f32, y: (f32, f32, f32)) -> f32 {
        let dt = (v - self.last_v) / Self::H * 2.;
        y.0 / (Self::L * Self::CS)
            + (Self::R + Self::RD) / Self::L * y.1
            + (Self::RD / Self::L - 1. / (Self::RD * Self::CP)) * y.2
            + 1. / Self::RD * dt
            - v / Self::L
    }

    fn rk4(&mut self, input: f32) -> f32 {
        let state = self.state;
        let y = state.1 * Self::NORMALIZE;

        let k00 = Self::H * Self::f0(state);
        let k01 = Self::H * Self::f1(self.last_v, state);
        let k02 = Self::H * self.f2(self.last_v, state);
        let y1 = (state.0 + k00 / 2., state.1 + k01 / 2., state.2 + k02 / 2.);

        let v = f32::midpoint(self.last_v, input);
        let k10 = Self::H * Self::f0(y1);
        let k11 = Self::H * Self::f1(v, y1);
        let k12 = Self::H * self.f2(v, y1);
        let y2 = (state.0 + k10 / 2., state.1 + k11 / 2., state.2 + k12 / 2.);

        let k20 = Self::H * Self::f0(y2);
        let k21 = Self::H * Self::f1(v, y2);
        let k22 = Self::H * self.f2(v, y2);
        let y3 = (state.0 + k20, state.1 + k21, state.2 + k22);

        self.last_v = v;
        let k30 = Self::H * Self::f0(y3);
        let k31 = Self::H * Self::f1(input, y3);
        let k32 = Self::H * self.f2(input, y3);

        self.last_v = input;
        self.state = (
            state.0 + (k00 + 2. * k10 + 2. * k20 + k30) / 6.,
            state.1 + (k01 + 2. * k11 + 2. * k21 + k31) / 6.,
            state.2 + (k02 + 2. * k12 + 2. * k22 + k32) / 6.,
        );
        y
    }
}

impl TransducerRecord {
    pub(crate) fn output_ultrasound(&self) -> Vec<f32> {
        let mut it = self.output_ultrasound_iter();
        std::iter::from_fn(|| it.next_frames(1)).flatten().collect()
    }

    pub(crate) fn output_ultrasound_iter(&self) -> OutputUltrasound<'_> {
        OutputUltrasound {
            voltage: DriveVoltage::new(self),
            model: T4010A1BVDModel {
                state: (0., 0., 0.),
                last_v: 0.,
            },
        }
    }
}

pub(crate) struct OutputUltrasound<'a> {
    voltage: DriveVoltage<'a>,
    model: T4010A1BVDModel,
}

impl OutputUltrasound<'_> {
    pub(crate) fn next_frames(&mut self, n: usize) -> Option<Vec<f32>> {
        let mut out = Vec::new();
        for _ in 0..n {
            out.extend(
                self.voltage
                    .next_wave()?
                    .into_iter()
                    .map(|v| self.model.rk4(v)),
            );
        }
        Some(out)
    }
}

impl Record {
    #[must_use]
    pub fn output_ultrasound(&self) -> RawFrame {
        let per_tr: Vec<Vec<f32>> = self
            .records
            .iter()
            .map(TransducerRecord::output_ultrasound)
            .collect();
        output_frame("p[a.u.]", &per_tr)
    }
}

#[cfg(test)]
mod tests {
    use tixel_rs::geometry::Point3;

    use crate::record::TransducerRecord;

    fn steady_peak(pulse_width: u8) -> f32 {
        let waves = 400;
        let p = TransducerRecord {
            pulse_width: vec![pulse_width; waves],
            phase: vec![0; waves],
            position: Point3::origin(),
        }
        .output_ultrasound();
        assert_eq!(p.len(), waves * 256);
        assert!(p.iter().all(|v| v.is_finite()));
        p[(waves - 10) * 256..]
            .iter()
            .fold(0.0f32, |m, v| m.max(v.abs()))
    }

    #[test]
    fn full_drive_settles_to_unit_amplitude() {
        let peak = steady_peak(128);
        assert!((peak - 1.0).abs() < 0.01, "{peak}");
    }

    #[test]
    fn amplitude_follows_the_fundamental_of_the_pulse() {
        let ratio = steady_peak(64) / steady_peak(128);
        let expected = (std::f32::consts::PI * 64.0 / 256.0).sin();
        assert!((ratio - expected).abs() < 0.02, "{ratio} {expected}");
    }
}
