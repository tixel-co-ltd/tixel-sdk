use core::f32::consts::PI;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use tixel_rs::geometry::{Geometry, Point3, Tixel, UnitQuaternion};
use tixel_rs::nalgebra::Quaternion;
use tixel_rs_firmware_emulator::{Drive, PlaybackConfig, SilencerMode, Unit};

pub(crate) const MAX_UNITS: usize = u8::MAX as usize;
const ROTATION_NORM_TOLERANCE: f32 = 1e-3;
const PULSE_WIDTH_PERIOD: f32 = 256.0;
const PHASE_PERIOD: f32 = 256.0;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub(crate) struct DevicePose {
    pub origin: [f32; 3],
    pub rotation: [f32; 4],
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

pub(crate) fn transducer_buffers(geometry: &Geometry) -> (Vec<[f32; 4]>, Vec<[f32; 4]>) {
    geometry
        .iter()
        .flat_map(|dev| {
            let dir = dev.axial_direction();
            dev.positions()
                .iter()
                .map(move |pos| ([pos.x, pos.y, pos.z, 0.0], [dir.x, dir.y, dir.z, 0.0]))
        })
        .unzip()
}

pub(crate) fn device_poses(geometry: &Geometry) -> Vec<DevicePose> {
    geometry
        .iter()
        .map(|dev| {
            let origin = dev.position(0);
            let rotation = dev.rotation();
            DevicePose {
                origin: [origin.x, origin.y, origin.z],
                rotation: [rotation.w, rotation.i, rotation.j, rotation.k],
            }
        })
        .collect()
}

#[derive(Debug, Error, PartialEq)]
pub(crate) enum GeometryError {
    #[error("the number of Units must be 1..={MAX_UNITS}, but {0} were given")]
    UnitCountOutOfRange(usize),
    #[error("Unit {unit} has a non-finite origin or rotation")]
    NonFinite { unit: usize },
    #[error("the rotation of Unit {unit} must be a unit quaternion, but its norm is {norm}")]
    RotationNotUnit { unit: usize, norm: f32 },
}

pub(crate) fn geometry_from_poses(poses: &[DevicePose]) -> Result<Geometry, GeometryError> {
    if !(1..=MAX_UNITS).contains(&poses.len()) {
        return Err(GeometryError::UnitCountOutOfRange(poses.len()));
    }
    poses
        .iter()
        .enumerate()
        .map(|(unit, pose)| {
            let [w, x, y, z] = pose.rotation;
            if pose
                .origin
                .iter()
                .chain(&pose.rotation)
                .any(|v| !v.is_finite())
            {
                return Err(GeometryError::NonFinite { unit });
            }
            let rotation = Quaternion::new(w, x, y, z);
            let norm = rotation.norm();
            if (norm - 1.0).abs() > ROTATION_NORM_TOLERANCE {
                return Err(GeometryError::RotationNotUnit { unit, norm });
            }
            Ok(Tixel::new(
                Point3::from(pose.origin),
                UnitQuaternion::from_quaternion(rotation),
            ))
        })
        .collect::<Result<Vec<_>, _>>()
        .map(Geometry::new)
}

pub(crate) fn extract_unit_states(units: &[Unit]) -> Vec<UnitState> {
    units
        .iter()
        .map(|unit| {
            let device = &unit.devices()[0];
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
    let channels = Tixel::TRANSDUCERS_PER_DEVICE;
    let mut out = Vec::with_capacity(units.len() * Tixel::NUM_TRANSDUCERS);
    for unit in units {
        let unmodulated = !mod_enabled && unit.is_sync_enabled();
        let drives: Vec<[Drive; Tixel::TRANSDUCERS_PER_DEVICE]> = unit
            .devices()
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
                enable: unit.devices()[device].output_mask()[ch] != 0,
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
    use tixel_rs::geometry::{Point3, Tixel, UnitQuaternion};
    use tixel_rs::value::{Emission, Intensity, Phase, SamplingConfig};

    use crate::harness::Harness;

    fn driven(phase: Phase, modulation: u8) -> Harness {
        let mut h = Harness::new(1);
        h.send(SetSilencer::disable());
        h.send(Modulation::new(
            SamplingConfig::new(NonZeroU16::MAX),
            &[modulation, modulation],
        ));
        let emissions = vec![
            vec![
                Emission {
                    phase,
                    intensity: Intensity(0xFF),
                };
                Tixel::NUM_TRANSDUCERS
            ];
            1
        ];
        h.send(Pattern::new(&emissions));
        h
    }

    #[test]
    fn transducer_buffers_flatten_every_unit() {
        let geometry = Geometry::new(vec![
            Tixel::default(),
            Tixel::new(Point3::new(0.0, 200.0, 0.0), UnitQuaternion::identity()),
        ]);
        let (positions, directions) = transducer_buffers(&geometry);
        assert_eq!(positions.len(), 2 * Tixel::NUM_TRANSDUCERS);
        assert_eq!(directions.len(), 2 * Tixel::NUM_TRANSDUCERS);
        let second = geometry.iter().nth(1).unwrap().position(0);
        assert_relative_eq!(
            positions[Tixel::NUM_TRANSDUCERS][..],
            [second.x, second.y, second.z, 0.0][..]
        );
        assert_relative_eq!(directions[0][..], [0.0, 0.0, 1.0, 0.0][..]);
    }

    #[test]
    fn device_poses_round_trip_through_the_geometry() {
        let geometry = Geometry::new(vec![
            Tixel::default(),
            Tixel::new(
                Point3::new(210.0, -10.5, 300.0),
                UnitQuaternion::from_euler_angles(0.3, -0.7, 1.1),
            ),
        ]);
        let poses = device_poses(&geometry);
        assert_eq!(poses[0].origin, [0.0; 3]);
        assert_eq!(poses[0].rotation, [1.0, 0.0, 0.0, 0.0]);
        let restored = geometry_from_poses(&poses).unwrap();
        assert_eq!(restored.num_devices(), 2);
        for (expected, actual) in geometry.iter().zip(restored.iter()) {
            assert_relative_eq!(expected.position(0), actual.position(0), epsilon = 1e-4);
            assert_relative_eq!(
                expected.rotation().angle_to(&actual.rotation()),
                0.0,
                epsilon = 1e-4
            );
        }
    }

    #[test]
    fn an_invalid_pose_is_refused() {
        let pose = DevicePose {
            origin: [0.0; 3],
            rotation: [2.0, 0.0, 0.0, 0.0],
        };
        assert!(matches!(
            geometry_from_poses(&[pose]),
            Err(GeometryError::RotationNotUnit { unit: 0, .. })
        ));
        assert_eq!(
            geometry_from_poses(&[]).unwrap_err(),
            GeometryError::UnitCountOutOfRange(0)
        );
        let identity = DevicePose {
            origin: [0.0; 3],
            rotation: [1.0, 0.0, 0.0, 0.0],
        };
        assert_eq!(
            geometry_from_poses(&vec![identity; MAX_UNITS + 1]).unwrap_err(),
            GeometryError::UnitCountOutOfRange(MAX_UNITS + 1)
        );
        assert_eq!(
            geometry_from_poses(&[
                identity,
                DevicePose {
                    origin: [f32::INFINITY, 0.0, 0.0],
                    ..identity
                }
            ])
            .unwrap_err(),
            GeometryError::NonFinite { unit: 1 }
        );
        assert_eq!(
            geometry_from_poses(&vec![identity; MAX_UNITS])
                .unwrap()
                .num_devices(),
            MAX_UNITS
        );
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
        let emissions = vec![
            (0..Tixel::NUM_TRANSDUCERS)
                .map(|idx| Emission {
                    phase: Phase(u8::from(idx == 0) * 128),
                    intensity: Intensity(0xFF),
                })
                .collect::<Vec<_>>(),
        ];
        h.send(Pattern::new(&emissions));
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
                .map(|i| if i % 2 == 0 { 0xFF } else { 0 })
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
