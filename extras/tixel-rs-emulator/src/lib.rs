#![allow(clippy::cast_possible_truncation)]

mod aabb;
mod error;
mod output_ultrasound;
mod output_voltage;
mod range;
mod raw;
mod record;
mod recorder;
mod sound_field;

pub use error::{EmulatorError, GridAxis, InvalidGrid};
pub use range::{AxisOrder, Grid, Range};
pub use raw::{RawColumn, RawFrame};
pub use record::Record;
pub use recorder::Recorder;
pub use sound_field::{Instant, InstantRecordOption, Rms, RmsRecordOption, SoundFieldOption};

use std::future::{Future, poll_fn};
use std::pin::pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::Poll;

use tixel_rs::Controller;
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs_firmware_emulator::{Chain, Drive, EmulatorTransport, WAVE_PERIOD};

use crate::record::TransducerRecord;

pub struct Emulator {
    geometry: Geometry,
}

impl Emulator {
    #[must_use]
    pub fn new(geometry: Geometry) -> Self {
        Self { geometry }
    }

    #[must_use]
    pub fn transducer_table(&self) -> RawFrame {
        let n = self.geometry.num_transducers();
        let mut dev_idx = Vec::with_capacity(n);
        let mut tr_idx = Vec::with_capacity(n);
        let (mut x, mut y, mut z) = (Vec::new(), Vec::new(), Vec::new());
        let (mut nx, mut ny, mut nz) = (Vec::new(), Vec::new(), Vec::new());
        for (dev, device) in self.geometry.iter().enumerate() {
            let dir = device.axial_direction();
            for (tr, p) in device.positions().iter().enumerate() {
                dev_idx.push(dev as u16);
                tr_idx.push(tr as u16);
                x.push(p.x);
                y.push(p.y);
                z.push(p.z);
                nx.push(dir.x);
                ny.push(dir.y);
                nz.push(dir.z);
            }
        }
        RawFrame {
            rows: n,
            columns: vec![
                ("dev_idx".to_string(), RawColumn::U16(dev_idx)),
                ("tr_idx".to_string(), RawColumn::U16(tr_idx)),
                ("x[mm]".to_string(), RawColumn::F32(x)),
                ("y[mm]".to_string(), RawColumn::F32(y)),
                ("z[mm]".to_string(), RawColumn::F32(z)),
                ("nx".to_string(), RawColumn::F32(nx)),
                ("ny".to_string(), RawColumn::F32(ny)),
                ("nz".to_string(), RawColumn::F32(nz)),
            ],
        }
    }

    pub async fn record<F>(&self, f: F) -> Result<Record, EmulatorError>
    where
        F: AsyncFnOnce(&mut Recorder) -> Result<(), EmulatorError>,
    {
        let transport = EmulatorTransport::new(self.geometry.num_devices());
        let (controller, connection) =
            Controller::open_with(&self.geometry, transport.clone()).await?;
        let mut running = pin!(connection.run(None));
        let mut work = pin!(async {
            controller.init().await?;
            let start_wave = transport.with_chain(|chain| chain.elapsed_waves());
            let waves = Arc::new(Mutex::new(Vec::new()));
            let sink = Arc::clone(&waves);
            transport.observe(move |chain| {
                sink.lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(drives_of(chain));
            });
            let mut recorder = Recorder::new(controller, transport.clone());
            f(&mut recorder).await?;
            let waves = std::mem::take(&mut *waves.lock().unwrap_or_else(PoisonError::into_inner));
            Ok::<_, EmulatorError>((waves, start_wave))
        });
        let (waves, start_wave) = poll_fn(|cx| {
            if let Poll::Ready(done) = work.as_mut().poll(cx) {
                return Poll::Ready(done);
            }
            let _ = running.as_mut().poll(cx);
            Poll::Pending
        })
        .await?;
        Ok(self.record_of(&waves, start_wave))
    }

    fn record_of(&self, waves: &[Vec<Drive>], start_wave: u64) -> Record {
        let records = self
            .geometry
            .iter()
            .flat_map(|device| device.positions().iter().copied())
            .enumerate()
            .map(|(idx, position)| TransducerRecord {
                pulse_width: waves.iter().map(|wave| wave[idx].pulse_width).collect(),
                phase: waves.iter().map(|wave| wave[idx].phase).collect(),
                position,
            })
            .collect();
        let period = WAVE_PERIOD.as_nanos() as u64;
        let start_ns = start_wave * period;
        Record::new(records, start_ns, start_ns + waves.len() as u64 * period)
    }
}

fn drives_of(chain: &Chain) -> Vec<Drive> {
    const CHANNELS: usize = Tixel::TRANSDUCERS_PER_BLOCK;
    chain
        .units()
        .iter()
        .flat_map(|unit| {
            (0..Tixel::NUM_TRANSDUCERS).map(|idx| {
                let wire = Tixel::wire_index(idx);
                unit.blocks()[wire / CHANNELS].output()[wire % CHANNELS]
            })
        })
        .collect()
}
