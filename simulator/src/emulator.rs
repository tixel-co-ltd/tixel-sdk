use core::f32::consts::PI;
use std::io;
use std::sync::{Arc, Mutex, PoisonError};

use tixel_rs::geometry::Tixel;
use tixel_rs_firmware_emulator::{Chain, Drive, PlaybackConfig, SilencerMode, UdpEmulator, Unit};
use tokio::runtime::Runtime;

const PULSE_WIDTH_PERIOD: f32 = 256.0;
const PHASE_PERIOD: f32 = 256.0;

struct Running {
    chain: Arc<Mutex<Chain>>,
    num_units: usize,
    _runtime: Runtime,
}

impl Running {
    fn spawn(port: u16, num_units: usize) -> io::Result<(Self, u16)> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()?;
        let emulator = runtime.block_on(UdpEmulator::bind(num_units, port))?;
        let port = emulator.port()?;
        let chain = emulator.chain();
        runtime.spawn(async move {
            if let Err(e) = emulator.run().await {
                tracing::error!("the emulated Units stopped: {e}");
            }
        });
        Ok((
            Self {
                chain,
                num_units,
                _runtime: runtime,
            },
            port,
        ))
    }
}

pub(crate) struct Emulator {
    port: u16,
    running: Option<Running>,
}

impl Emulator {
    pub(crate) fn new(port: u16, num_units: usize) -> io::Result<Self> {
        let (running, port) = Running::spawn(port, num_units)?;
        Ok(Self {
            port,
            running: Some(running),
        })
    }

    pub(crate) fn port(&self) -> u16 {
        self.port
    }

    pub(crate) fn resize(&mut self, num_units: usize) -> io::Result<()> {
        let previous = match self.running.take() {
            Some(running) if running.num_units == num_units => {
                self.running = Some(running);
                return Ok(());
            }
            Some(running) => Some(running.num_units),
            None => None,
        };
        match Running::spawn(self.port, num_units) {
            Ok((rebuilt, _)) => {
                self.running = Some(rebuilt);
                Ok(())
            }
            Err(e) => {
                self.running = previous.and_then(|num_units| {
                    Running::spawn(self.port, num_units)
                        .ok()
                        .map(|(running, _)| running)
                });
                Err(e)
            }
        }
    }

    pub(crate) fn sample<R>(&self, f: impl FnOnce(&[Unit]) -> R) -> Option<R> {
        self.running.as_ref().map(|running| {
            f(running
                .chain
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .units())
        })
    }
}

#[derive(Debug, PartialEq)]
pub(crate) struct TransState {
    pub amp: f32,
    pub phase: f32,
    pub enable: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Playback {
    pub bank: u8,
    pub divider: u16,
    pub size: u16,
    pub index: u16,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct UnitState {
    pub unit_id: Option<u8>,
    pub sync_enabled: bool,
    pub silencer_fixed_update_rate: bool,
    pub silencer_intensity: u16,
    pub silencer_phase: u16,
    pub modulation: Playback,
    pub mod_buffer: Vec<u8>,
    pub pattern: Playback,
}

pub(crate) fn extract_unit_states(units: &[Unit]) -> Vec<UnitState> {
    units
        .iter()
        .map(|unit| {
            let device = &unit.blocks()[0];
            let silencer = device.silencer();
            let playback = |(bank, index): (u8, u16), configs: &[PlaybackConfig]| {
                let config = configs[usize::from(bank)];
                Playback {
                    bank,
                    divider: config.divider,
                    size: config.size,
                    index,
                }
            };
            let modulation = playback(device.modulation_position(), device.modulation_configs());
            UnitState {
                unit_id: unit.unit_id(),
                sync_enabled: unit.is_sync_enabled(),
                silencer_fixed_update_rate: silencer.intensity.mode
                    == SilencerMode::FixedUpdateRate,
                silencer_intensity: silencer.intensity.value,
                silencer_phase: silencer.phase.value,
                mod_buffer: device.modulation_buffer(modulation.bank).to_vec(),
                modulation,
                pattern: playback(device.pattern_position(), device.pattern_configs()),
            }
        })
        .collect()
}

pub(crate) fn extract_states(units: &[Unit], mod_enabled: bool) -> Vec<TransState> {
    let channels = Tixel::TRANSDUCERS_PER_BLOCK;
    let mut out = Vec::with_capacity(units.len() * Tixel::NUM_TRANSDUCERS);
    for unit in units {
        let unmodulated = !mod_enabled && unit.is_sync_enabled();
        let drives: Vec<[Drive; Tixel::TRANSDUCERS_PER_BLOCK]> = unit
            .blocks()
            .iter()
            .map(|device| {
                if unmodulated {
                    device.unmodulated_output()
                } else {
                    *device.output()
                }
            })
            .collect();
        out.extend((0..Tixel::NUM_TRANSDUCERS).map(|idx| {
            let wire = Tixel::wire_index(idx);
            let (device, ch) = (wire / channels, wire % channels);
            let drive = drives[device][ch];
            TransState {
                amp: (PI * f32::from(drive.pulse_width) / PULSE_WIDTH_PERIOD).sin(),
                phase: 2.0 * PI * f32::from(drive.phase) / PHASE_PERIOD,
                enable: unit.blocks()[device].output_mask()[ch],
            }
        }));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    use core::num::NonZeroU16;

    use approx::assert_relative_eq;
    use tixel_rs::commands::{FixedUpdateRate, Modulation, Pattern, SetOutputMask, SetSilencer};
    use tixel_rs::value::{Intensity, Phase, SamplingConfig};

    use crate::harness::Harness;

    fn driven(phase: Phase, modulation: u8) -> Harness {
        let mut h = Harness::new(1);
        h.send(SetSilencer::disable());
        h.send(Modulation::new(
            SamplingConfig::new(NonZeroU16::MAX),
            &[modulation, modulation],
        ));
        let phases = vec![vec![phase; Tixel::NUM_TRANSDUCERS]; 1];
        let intensities = vec![vec![Intensity(0xFF); Tixel::NUM_TRANSDUCERS]; 1];
        h.send(Pattern::new(&phases, &intensities));
        h
    }

    #[test]
    fn a_resize_to_the_same_number_of_units_keeps_the_emulator() {
        let mut emulator = Emulator::new(0, 2).unwrap();
        let chain = Arc::clone(&emulator.running.as_ref().unwrap().chain);
        emulator.resize(2).unwrap();
        assert!(Arc::ptr_eq(
            &emulator.running.as_ref().unwrap().chain,
            &chain
        ));
        assert_eq!(emulator.sample(<[Unit]>::len), Some(2));
    }

    #[test]
    fn a_resize_to_another_number_of_units_rebuilds_the_emulator_on_the_same_port() {
        let mut emulator = Emulator::new(0, 1).unwrap();
        let port = emulator.port();
        emulator.resize(3).unwrap();
        assert_eq!(emulator.sample(<[Unit]>::len), Some(3));
        emulator.resize(1).unwrap();
        assert_eq!(emulator.sample(<[Unit]>::len), Some(1));
        assert_eq!(emulator.port(), port);
    }

    #[test]
    fn modulation_gating_only_changes_the_amplitude() {
        let h = driven(Phase(64), 0x00);
        let modulated = h.states(true);
        assert!(modulated.iter().all(|s| s.amp == 0.0));

        let unmodulated = h.states(false);
        for state in &unmodulated {
            assert_relative_eq!(state.amp, 1.0);
            assert_relative_eq!(state.phase, PI / 2.0);
        }
        assert_eq!(
            modulated.iter().map(|s| s.phase).collect::<Vec<_>>(),
            unmodulated.iter().map(|s| s.phase).collect::<Vec<_>>()
        );
    }

    #[test]
    fn unit_state_reports_the_configured_pattern_and_modulation() {
        let h = driven(Phase(0), 0xFF);
        let states = h.unit_states();
        assert_eq!(states.len(), 1);
        let state = &states[0];
        assert_eq!(state.unit_id, Some(0));
        assert!(state.sync_enabled);
        assert_eq!(state.pattern.size, 1);
        assert_eq!(state.pattern.index, 0);
        assert_eq!(state.modulation.size, 2);
        assert_eq!(state.modulation.divider, u16::MAX);
        assert_eq!(state.mod_buffer, vec![0xFF, 0xFF]);
    }

    #[test]
    fn every_transducer_of_every_unit_has_a_state() {
        let h = Harness::new(2);
        assert_eq!(h.states(true).len(), 2 * Tixel::NUM_TRANSDUCERS);
        assert_eq!(h.unit_states().len(), 2);
    }

    #[test]
    fn transducers_follow_the_grid_order() {
        let mut h = Harness::new(1);
        h.send(SetSilencer::disable());
        let phases = vec![
            (0..Tixel::NUM_TRANSDUCERS)
                .map(|idx| Phase(u8::from(idx == 0) * 128))
                .collect::<Vec<_>>(),
        ];
        let intensities = vec![vec![Intensity(0xFF); Tixel::NUM_TRANSDUCERS]];
        h.send(Pattern::new(&phases, &intensities));
        let states = h.states(true);
        assert_relative_eq!(states[0].phase, PI);
        assert!(states[1..].iter().all(|s| s.phase == 0.0));
    }

    #[test]
    fn output_mask_is_reflected_in_the_state() {
        let mut h = Harness::new(1);
        assert!(h.states(true).iter().all(|s| s.enable));

        let masks = vec![
            (0..Tixel::NUM_TRANSDUCERS)
                .map(|i| i % 2 == 0)
                .collect::<Vec<_>>(),
        ];
        h.send(SetOutputMask { masks });

        let states = h.states(true);
        assert!(states.iter().step_by(2).all(|s| s.enable));
        assert!(states.iter().skip(1).step_by(2).all(|s| !s.enable));
    }

    #[test]
    fn silencer_mode_switches_the_reported_values() {
        let mut h = Harness::new(1);
        assert!(!h.unit_states()[0].silencer_fixed_update_rate);

        h.send(SetSilencer::new(FixedUpdateRate {
            intensity: NonZeroU16::new(3).unwrap(),
            phase: NonZeroU16::new(5).unwrap(),
        }));

        let state = h.unit_states().into_iter().next().unwrap();
        assert!(state.silencer_fixed_update_rate);
        assert_eq!(state.silencer_intensity, 3);
        assert_eq!(state.silencer_phase, 5);
    }
}
