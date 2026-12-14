#![allow(clippy::cast_possible_truncation)]

use std::time::Duration;

use tixel_rs::common::ULTRASOUND_PERIOD;
use tixel_rs::geometry::Point3;
use tixel_rs::params::ULTRASOUND_FREQ_HZ;
use tixel_rs::value::PULSE_WIDTH_PERIOD;

pub(crate) const ULTRASOUND_PERIOD_COUNT: usize = PULSE_WIDTH_PERIOD as usize;
pub(crate) const DRIVE_VOLTAGE: f32 = 18.0;
pub(crate) const TS: f32 = 1.0 / (ULTRASOUND_FREQ_HZ as f32 * ULTRASOUND_PERIOD_COUNT as f32);

use crate::aabb::Aabb;
use crate::raw::{RawColumn, RawFrame};

pub(crate) struct TransducerRecord {
    pub(crate) pulse_width: Vec<u8>,
    pub(crate) phase: Vec<u8>,
    pub(crate) position: Point3<f32>,
}

pub struct Record {
    pub(crate) records: Vec<TransducerRecord>,
    pub(crate) aabb: Aabb,
    start_ns: u64,
    end_ns: u64,
}

fn transposed<T>(
    rows: usize,
    cols: usize,
    label: impl Fn(usize) -> String,
    wrap: fn(Vec<T>) -> RawColumn,
    at: impl Fn(usize, usize) -> T,
) -> RawFrame {
    let columns = (0..cols)
        .map(|col| {
            (
                label(col),
                wrap((0..rows).map(|row| at(row, col)).collect()),
            )
        })
        .collect();
    RawFrame { rows, columns }
}

pub(crate) fn output_frame(label: &str, per_tr: &[Vec<f32>]) -> RawFrame {
    transposed(
        per_tr.len(),
        per_tr.first().map_or(0, Vec::len),
        |col| format!("{label}@{col}[25us/{ULTRASOUND_PERIOD_COUNT}]"),
        RawColumn::F32,
        |row, col| per_tr[row][col],
    )
}

impl Record {
    pub(crate) fn new(records: Vec<TransducerRecord>, start_ns: u64, end_ns: u64) -> Self {
        let aabb = Aabb::from_points(records.iter().map(|tr| tr.position));
        Self {
            records,
            aabb,
            start_ns,
            end_ns,
        }
    }

    #[must_use]
    pub fn start(&self) -> Duration {
        Duration::from_nanos(self.start_ns)
    }

    #[must_use]
    pub fn end(&self) -> Duration {
        Duration::from_nanos(self.end_ns)
    }

    #[must_use]
    pub fn num_transducers(&self) -> usize {
        self.records.len()
    }

    #[must_use]
    pub fn num_samples(&self) -> usize {
        self.records.first().map_or(0, |r| r.pulse_width.len())
    }

    #[must_use]
    pub fn phase(&self) -> RawFrame {
        transposed(
            self.num_transducers(),
            self.num_samples(),
            |col| {
                format!(
                    "phase@{}[ns]",
                    col as u64 * ULTRASOUND_PERIOD.as_nanos() as u64
                )
            },
            RawColumn::U8,
            |row, col| self.records[row].phase[col],
        )
    }

    #[must_use]
    pub fn pulse_width(&self) -> RawFrame {
        transposed(
            self.num_transducers(),
            self.num_samples(),
            |col| {
                format!(
                    "pulse_width@{}[ns]",
                    col as u64 * ULTRASOUND_PERIOD.as_nanos() as u64
                )
            },
            RawColumn::U8,
            |row, col| self.records[row].pulse_width[col],
        )
    }
}
