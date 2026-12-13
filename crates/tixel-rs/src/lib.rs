#![cfg_attr(not(test), no_std)]

extern crate alloc;
#[cfg(feature = "std")]
extern crate std;

#[cfg(feature = "std")]
mod client;
pub mod commands;
mod controller;
mod datagram;
mod device_info;
pub mod error;
#[doc(hidden)]
pub mod instruction;
mod lock;
#[cfg(test)]
mod test_support;
mod transport;
pub mod udp;

#[doc(hidden)]
pub use tixel_rs_core::protocol;
pub use tixel_rs_core::{common, geometry, nalgebra, params, units, value};

#[cfg(feature = "std")]
pub use client::Client;
#[doc(hidden)]
pub use controller::UnitEntry;
pub use controller::{Controller, DeviceStats, InflightFrames, InitError, Response};
pub use datagram::{Datagram, Frame, FrameIter, Frames};
pub use device_info::{DeviceInfo, SerialNumber};
pub use error::{Error, ErrorKind, PayloadError, SilencerAxis};
pub use instruction::FirmwareConfig;
pub use tixel_rs_core::{
    Angle, Device, FirmwareVersion, Freq, Geometry, Length, Point3, Quaternion, Tixel,
    TransducerMask, TransducerMaskError, UnitQuaternion, UnitVector3, Vector3, Velocity, offset,
    point,
};
pub use transport::{Transport, TransportError};
#[cfg(feature = "std")]
pub use udp::TokioUdpTransport;
pub use udp::{Interface, TransportOption, UdpError};

#[cfg(test)]
mod tests {
    use bytes::BytesMut;

    use crate::commands::{
        Command, ConfigFociTransducers, ConfigureFociGeometry, Distribution, FixedCompletionTime,
        FixedUpdateRate, FociStm, FociStmOption, Modulation, Operation, Pattern, PatternEncoding,
        PatternStm, PatternStmOption, SetOutputMask, SetPhaseCorrection, SetPulseWidthTable,
        SetSilencer, StmIntensity, WriteFociBuffer, WritePatternFused, WritePatternIntensity,
        WritePatternPhase,
    };
    use crate::error::SilencerAxis;
    use crate::{Error, Frames, Geometry, PayloadError, Tixel};
    use core::num::NonZeroU16;
    use core::time::Duration;
    use tixel_protocol::{
        OUTPUT_MASK_ALL_ON, OUTPUT_MASK_UNIT_SIZE, PATTERN_DATA_SIZE, TRANSDUCERS_PER_BLOCK,
    };
    use tixel_rs_core::params::MOD_BUFFER_SAMPLES;
    use tixel_rs_core::protocol::Tag;
    use tixel_rs_core::value::{
        ControlPoint, ControlPoints, Intensity, LoopBehavior, ModulationBank, PatternBank, Phase,
        PulseWidth, SamplingConfig, TransitionMode,
    };

    fn geometry(units: usize) -> Geometry {
        Geometry::new((0..units).map(|_| Tixel::default()))
    }

    fn encode(geometry: &Geometry, cmd: impl Command) -> Result<Frames, Error> {
        Frames::encode(geometry, cmd)
    }

    fn divide(n: u16) -> SamplingConfig {
        SamplingConfig::new(NonZeroU16::new(n).unwrap())
    }

    fn freq_1k() -> SamplingConfig {
        divide(40)
    }

    fn tags(frames: &Frames) -> Vec<Tag> {
        frames.iter().map(|f| f.datagrams()[0].tag).collect()
    }

    fn payload(frames: &Frames, frame: usize, device: usize) -> Vec<u8> {
        frames
            .frame(frame)
            .unwrap()
            .datagram_for(device)
            .payload()
            .to_vec()
    }

    #[test]
    fn a_full_pattern_is_sent_as_one_fused_frame() {
        let geometry = geometry(2);
        let phases = geometry.phase_buffer();
        let intensities = geometry.intensity_buffer();
        let frames = encode(
            &geometry,
            Pattern {
                transition_mode: TransitionMode::Ext,
                ..Pattern::new(&phases, &intensities)
            },
        )
        .unwrap();
        assert_eq!(tags(&frames), vec![Tag::ArrayWritePatternFused]);
        let frame = frames.frame(0).unwrap();
        assert_eq!(frame.distribution(), Distribution::PerDevice);
        assert_eq!(
            &payload(&frames, 0, 1)[..2],
            &[0, TransitionMode::Ext.to_wire()]
        );
    }

    #[test]
    fn a_pattern_with_an_explicit_bank_writes_that_bank() {
        let geometry = geometry(1);
        let phases = geometry.phase_buffer();
        let intensities = geometry.intensity_buffer();
        let frames = encode(
            &geometry,
            Pattern::with_bank(PatternBank::B1, &phases, &intensities),
        )
        .unwrap();
        assert_eq!(payload(&frames, 0, 0)[0], 1);
    }

    #[test]
    fn write_pattern_fused_puts_each_lane_phases_before_its_intensities() {
        let geometry = geometry(1);
        let phases = vec![
            (0..Tixel::NUM_TRANSDUCERS)
                .map(|idx| Phase(Tixel::wire_index(idx) as u8))
                .collect::<Vec<_>>(),
        ];
        let intensities = vec![
            (0..Tixel::NUM_TRANSDUCERS)
                .map(|idx| Intensity(!(Tixel::wire_index(idx) as u8)))
                .collect::<Vec<_>>(),
        ];
        let op = WritePatternFused {
            bank: PatternBank::B0,
            transition_mode: TransitionMode::SyncIdx,
            phases: &phases,
            intensities: (&intensities).into(),
        };
        let mut buf = BytesMut::new();
        op.encode(&geometry[0], &mut buf).unwrap();

        assert_eq!(buf.len(), 2 + 2 * Tixel::NUM_TRANSDUCERS);
        assert_eq!(&buf[..2], &[0, TransitionMode::SyncIdx.to_wire()]);
        for (lane, body) in buf[2..].chunks(2 * PATTERN_DATA_SIZE).enumerate() {
            let (phases, intensities) = body.split_at(PATTERN_DATA_SIZE);
            for offset in 0..PATTERN_DATA_SIZE {
                let wire = (lane * PATTERN_DATA_SIZE + offset) as u8;
                assert_eq!(phases[offset], wire);
                assert_eq!(intensities[offset], !wire);
            }
        }
    }

    #[test]
    fn a_packed_pattern_writes_one_command_per_sample() {
        let geometry = geometry(1);
        let phases = geometry.phase_buffer();
        let intensities = geometry.intensity_buffer();
        let frames = encode(
            &geometry,
            Pattern {
                encoding: PatternEncoding::Packed62,
                ..Pattern::new(&phases, &intensities)
            },
        )
        .unwrap();
        assert_eq!(
            tags(&frames),
            vec![
                Tag::ArrayWritePatternPacked,
                Tag::ArrayConfigPattern,
                Tag::ArrayChangePatternBank,
            ]
        );
        assert_eq!(
            frames.frame(0).unwrap().distribution(),
            Distribution::PerDevice
        );
    }

    #[test]
    fn write_pattern_phase_encodes_the_header_and_the_wire_order() {
        let geometry = geometry(1);
        let mut phases = geometry.phase_buffer();
        phases[0][1] = Phase(0x41);
        let op = WritePatternPhase {
            bank: PatternBank::B1,
            index: 3,
            phases: &phases,
        };
        let mut buf = BytesMut::new();
        op.encode(&geometry[0], &mut buf).unwrap();
        assert_eq!(buf.len(), 4 + Tixel::NUM_TRANSDUCERS);
        assert_eq!(&buf[..4], &[1, 0, 3, 0]);
        let wire = 4 + Tixel::wire_index(1);
        assert_eq!(buf[wire], 0x41);
        assert!(
            buf[4..]
                .iter()
                .enumerate()
                .all(|(i, b)| i + 4 == wire || *b == 0x00)
        );
    }

    #[test]
    fn write_pattern_intensity_carries_the_raw_eight_bit_intensity() {
        let geometry = geometry(1);
        let mut intensities = geometry.intensity_buffer();
        intensities[0][1] = Intensity(0xA5);
        let op = WritePatternIntensity {
            bank: PatternBank::B0,
            index: 0,
            intensities: (&intensities).into(),
        };
        let mut buf = BytesMut::new();
        op.encode(&geometry[0], &mut buf).unwrap();
        assert_eq!(buf[4 + Tixel::wire_index(1)], 0xA5);
    }

    #[test]
    fn pattern_rejects_wrong_buffer_shape() {
        let phases = vec![vec![Phase::ZERO; Tixel::NUM_TRANSDUCERS]];
        let intensities = vec![vec![Intensity::MAX; Tixel::NUM_TRANSDUCERS]];
        assert!(matches!(
            encode(&geometry(2), Pattern::new(&phases, &intensities)),
            Err(Error::InvalidPayload(PayloadError::DeviceDataOutOfRange {
                device: 1,
                len: 1
            }))
        ));
    }

    #[test]
    fn a_uniform_pattern_intensity_encodes_like_a_filled_buffer() {
        let geometry = geometry(2);
        let phases = geometry.phase_buffer();
        let filled = vec![vec![Intensity(0x42); Tixel::NUM_TRANSDUCERS]; 2];
        for encoding in [PatternEncoding::Full, PatternEncoding::Packed62] {
            let uniform = encode(
                &geometry,
                Pattern {
                    encoding,
                    ..Pattern::new(&phases, Intensity(0x42))
                },
            )
            .unwrap();
            let buffer = encode(
                &geometry,
                Pattern {
                    encoding,
                    ..Pattern::new(&phases, &filled)
                },
            )
            .unwrap();
            for device in 0..2 {
                assert_eq!(payload(&uniform, 0, device), payload(&buffer, 0, device));
            }
        }
    }

    #[test]
    fn modulation_splits_into_chunks_and_config() {
        let data = vec![0x80u8; 250];
        let frames = encode(&geometry(1), Modulation::new(freq_1k(), &data)).unwrap();
        assert_eq!(frames.len(), 5);
        let tags = tags(&frames);
        assert_eq!(tags[0], Tag::ArrayWriteModulationBuf);
        assert_eq!(tags[2], Tag::ArrayWriteModulationBuf);
        assert_eq!(tags[3], Tag::ArrayConfigModulation);
        assert_eq!(tags[4], Tag::ArrayChangeModulationBank);
        assert!(
            frames
                .iter()
                .all(|f| f.distribution() == Distribution::Broadcast)
        );
    }

    #[test]
    fn output_mask_packs_one_bit_per_transducer_into_a_u16_per_block() {
        let masks: Vec<Vec<bool>> = (0..2)
            .map(|unit| {
                (0..Tixel::NUM_TRANSDUCERS)
                    .map(|i| (unit + i) % 3 == 0)
                    .collect()
            })
            .collect();
        let frames = encode(&geometry(2), SetOutputMask { masks }).unwrap();

        assert_eq!(frames.len(), 1);
        let frame = frames.frame(0).unwrap();
        assert_eq!(frame.datagrams()[0].tag, Tag::ArrayWriteOutputMask);
        assert_eq!(frame.distribution(), Distribution::PerDevice);
        assert_eq!(frame.datagrams().len(), 2);
        for (unit, datagram) in frame.datagrams().iter().enumerate() {
            let payload = datagram.payload();
            assert_eq!(payload.len(), OUTPUT_MASK_UNIT_SIZE);
            for idx in 0..Tixel::NUM_TRANSDUCERS {
                let wire = Tixel::wire_index(idx);
                let block = wire / TRANSDUCERS_PER_BLOCK;
                let bits = u16::from_le_bytes([payload[2 * block], payload[2 * block + 1]]);
                assert_eq!(
                    bits >> (wire % TRANSDUCERS_PER_BLOCK) & 1 == 1,
                    (unit + idx) % 3 == 0
                );
            }
        }
    }

    #[test]
    fn phase_correction_sends_one_offset_per_transducer_of_every_unit() {
        let phases: Vec<Vec<Phase>> = (0..2)
            .map(|unit| {
                (0..Tixel::NUM_TRANSDUCERS)
                    .map(|i| Phase((unit * 2 + i) as u8))
                    .collect()
            })
            .collect();
        let frames = encode(&geometry(2), SetPhaseCorrection { phases }).unwrap();

        assert_eq!(frames.len(), 1);
        let frame = frames.frame(0).unwrap();
        assert_eq!(frame.datagrams()[0].tag, Tag::ArrayWritePhaseCorrection);
        assert_eq!(frame.distribution(), Distribution::PerDevice);
        assert_eq!(frame.datagrams().len(), 2);
        for (unit, datagram) in frame.datagrams().iter().enumerate() {
            let payload = datagram.payload();
            assert_eq!(payload.len(), Tixel::NUM_TRANSDUCERS);
            for idx in 0..Tixel::NUM_TRANSDUCERS {
                assert_eq!(payload[Tixel::wire_index(idx)], (unit * 2 + idx) as u8);
            }
        }
    }

    #[test]
    fn phase_correction_rejects_a_buffer_that_does_not_match_the_geometry() {
        let phases = vec![vec![Phase::ZERO; Tixel::NUM_TRANSDUCERS]];
        assert!(matches!(
            encode(&geometry(2), SetPhaseCorrection { phases }),
            Err(Error::InvalidPayload(
                PayloadError::DeviceDataOutOfRange { .. }
            ))
        ));

        let phases = vec![vec![Phase::ZERO; 8]];
        assert!(matches!(
            encode(&geometry(1), SetPhaseCorrection { phases }),
            Err(Error::InvalidPayload(
                PayloadError::TransducerCountMismatch {
                    device: 0,
                    got: 8,
                    ..
                }
            ))
        ));
    }

    #[test]
    fn output_mask_rejects_a_buffer_that_does_not_match_the_geometry() {
        let masks = vec![vec![true; Tixel::NUM_TRANSDUCERS]];
        assert!(matches!(
            encode(&geometry(2), SetOutputMask { masks }),
            Err(Error::InvalidPayload(
                PayloadError::DeviceDataOutOfRange { .. }
            ))
        ));

        let masks = vec![vec![true; 8]];
        assert!(matches!(
            encode(&geometry(1), SetOutputMask { masks }),
            Err(Error::InvalidPayload(
                PayloadError::TransducerCountMismatch { .. }
            ))
        ));
    }

    #[test]
    fn the_default_output_mask_buffer_passes_every_transducer() {
        let geometry = geometry(1);
        let masks = geometry.output_mask_buffer();
        assert!(masks[0].iter().all(|&on| on));
        let frames = encode(&geometry, SetOutputMask { masks }).unwrap();
        assert!(
            payload(&frames, 0, 0)
                .chunks(2)
                .all(|b| u16::from_le_bytes([b[0], b[1]]) == OUTPUT_MASK_ALL_ON)
        );
    }

    #[test]
    fn pulse_width_chunks_cover_the_table_in_order() {
        let table = core::array::from_fn(|i| PulseWidth::new((i / 2) as u8).unwrap());
        let frames = encode(&geometry(1), SetPulseWidthTable { table }).unwrap();
        let mut covered = Vec::new();
        for i in 0..frames.len() {
            let p = payload(&frames, i, 0);
            let offset = u32::from_le_bytes(p[..4].try_into().unwrap()) as usize;
            let len = u16::from_le_bytes([p[4], p[5]]) as usize;
            assert_eq!(offset, covered.len());
            assert_eq!(p.len(), 6 + len);
            covered.extend_from_slice(&p[6..]);
        }
        assert_eq!(
            covered,
            (0..tixel_protocol::PWE_TABLE_SIZE)
                .map(|i| (i / 2) as u8)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn write_modulation_buffer_offsets_into_the_bank() {
        let data = vec![0x80u8; 4];
        let frames = encode(
            &geometry(1),
            crate::commands::WriteModulationBuffer {
                bank: ModulationBank::B1,
                offset: 7,
                data: &data,
            },
        )
        .unwrap();
        assert_eq!(
            &payload(&frames, 0, 0)[..6],
            &[
                ((MOD_BUFFER_SAMPLES + 7) as u32).to_le_bytes().as_slice(),
                &4u16.to_le_bytes()
            ]
            .concat()[..]
        );
    }

    #[test]
    fn strict_silencer_is_checked_against_the_pattern_of_the_same_device() {
        let points = line(20);
        let fast = foci_stm(&points, 20);
        let silencer = completion(Duration::from_micros(750), Duration::from_micros(750));
        assert!(
            encode(
                &geometry(2),
                (
                    crate::commands::each(|dev: &crate::Device| {
                        (dev.idx() == 0).then_some(silencer)
                    }),
                    crate::commands::each(|dev: &crate::Device| {
                        (dev.idx() == 1).then(|| fast.clone())
                    }),
                ),
            )
            .is_ok()
        );
        assert!(matches!(
            encode(
                &geometry(2),
                (
                    silencer,
                    crate::commands::each(|dev: &crate::Device| {
                        (dev.idx() == 1).then(|| fast.clone())
                    }),
                ),
            ),
            Err(Error::InvalidPayload(PayloadError::SilencerConstraint {
                divider: 20,
                ..
            }))
        ));
    }

    #[test]
    fn a_slower_pattern_on_another_device_does_not_hide_a_violation() {
        let points = line(20);
        let silencer = completion(Duration::from_micros(750), Duration::from_micros(750));
        assert!(matches!(
            encode(
                &geometry(2),
                (
                    silencer,
                    crate::commands::each(|dev: &crate::Device| {
                        Some(foci_stm(&points, if dev.idx() == 0 { 20 } else { 100 }))
                    }),
                ),
            ),
            Err(Error::InvalidPayload(PayloadError::SilencerConstraint {
                divider: 20,
                ..
            }))
        ));
    }

    #[test]
    fn pulse_width_splits_the_table_into_three_chunks() {
        let table = [PulseWidth::new(0x40).unwrap(); tixel_protocol::PWE_TABLE_SIZE];
        let frames = encode(&geometry(1), SetPulseWidthTable { table }).unwrap();
        assert_eq!(frames.len(), 3);
        assert!(
            tags(&frames)
                .iter()
                .all(|t| *t == Tag::ArrayWritePulseWidthBuf)
        );
        assert!(
            frames
                .iter()
                .all(|f| f.distribution() == Distribution::Broadcast)
        );
    }

    #[test]
    fn pulse_width_accepts_the_maximum_width() {
        let table = [PulseWidth::MAX; tixel_protocol::PWE_TABLE_SIZE];
        assert!(encode(&geometry(1), SetPulseWidthTable { table }).is_ok());
    }

    #[test]
    fn modulation_rejects_oversized_table() {
        let data = vec![0x80u8; MOD_BUFFER_SAMPLES + 1];
        assert!(matches!(
            encode(&geometry(1), Modulation::new(freq_1k(), &data)),
            Err(Error::InvalidPayload(PayloadError::ModulationSizeOutOfRange { size }))
                if size == MOD_BUFFER_SAMPLES + 1
        ));
    }

    #[test]
    fn modulation_rejects_empty_data() {
        assert!(matches!(
            encode(&geometry(1), Modulation::new(freq_1k(), &[])),
            Err(Error::InvalidPayload(PayloadError::ModulationDataEmpty))
        ));
    }

    #[test]
    fn modulation_accepts_the_carrier_frequency_as_the_sampling_rate() {
        let data = vec![0x80u8; 4];
        assert!(
            encode(
                &geometry(1),
                Modulation::new(SamplingConfig::FREQ_40K, &data)
            )
            .is_ok()
        );
    }

    #[test]
    fn modulation_encodes_the_table_length_and_divider() {
        let data = vec![0x80u8; 4];
        let frames = encode(&geometry(1), Modulation::new(freq_1k(), &data)).unwrap();
        assert_eq!(tags(&frames)[1], Tag::ArrayConfigModulation);
        assert_eq!(payload(&frames, 1, 0), vec![0, 0, 4, 0, 40, 0, 0, 0]);
    }

    #[test]
    fn modulation_writes_into_the_requested_bank() {
        let geometry = geometry(1);
        let data = vec![0x80u8; 4];
        let back = encode(
            &geometry,
            Modulation {
                loop_behavior: LoopBehavior::ONCE,
                transition_mode: TransitionMode::SyncIdx,
                ..Modulation::with_bank(ModulationBank::B1, freq_1k(), &data)
            },
        )
        .unwrap();
        assert_eq!(
            &payload(&back, 0, 0)[..4],
            &(MOD_BUFFER_SAMPLES as u32).to_le_bytes()
        );
        assert_eq!(payload(&back, 1, 0), vec![1, 0, 4, 0, 40, 0, 1, 0]);
        assert_eq!(payload(&back, 2, 0), vec![1, 1]);

        let front = encode(
            &geometry,
            Modulation {
                transition_mode: TransitionMode::Ext,
                ..Modulation::new(freq_1k(), &data)
            },
        )
        .unwrap();
        assert_eq!(&payload(&front, 0, 0)[..4], &[0, 0, 0, 0]);
        assert_eq!(payload(&front, 2, 0), vec![0, 2]);
    }

    #[test]
    fn silencer_encodes_the_mode_and_both_axis_values() {
        let frames = encode(&geometry(1), SetSilencer::default()).unwrap();
        assert_eq!(frames.len(), 1);
        let frame = frames.frame(0).unwrap();
        assert_eq!(frame.datagrams()[0].tag, Tag::ArrayConfigSilencer);
        assert_eq!(frame.distribution(), Distribution::Broadcast);
        assert_eq!(payload(&frames, 0, 0), vec![1, 1, 40, 0, 10, 0]);

        let relaxed = encode(
            &geometry(1),
            SetSilencer::new(FixedCompletionTime {
                strict_mode: false,
                ..FixedCompletionTime::default()
            }),
        )
        .unwrap();
        assert_eq!(payload(&relaxed, 0, 0), vec![1, 0, 40, 0, 10, 0]);
    }

    #[test]
    fn a_disabled_silencer_encodes_a_saturated_update_rate() {
        let frames = encode(&geometry(1), SetSilencer::disable()).unwrap();
        assert_eq!(payload(&frames, 0, 0), vec![0, 0, 0x00, 0xFF, 0x00, 0xFF]);
    }

    #[test]
    fn composite_sequence_preserves_order() {
        let geometry = geometry(1);
        let phases = geometry.phase_buffer();
        let intensities = geometry.intensity_buffer();
        let data = vec![0x80u8; 100];
        let frames = encode(
            &geometry,
            (
                SetSilencer::default(),
                Pattern::new(&phases, &intensities),
                Modulation::new(freq_1k(), &data),
            ),
        )
        .unwrap();
        assert_eq!(
            tags(&frames),
            vec![
                Tag::ArrayConfigSilencer,
                Tag::ArrayWritePatternFused,
                Tag::ArrayWriteModulationBuf,
                Tag::ArrayConfigModulation,
                Tag::ArrayChangeModulationBank,
            ]
        );
    }

    #[test]
    fn empty_geometry_is_rejected() {
        assert!(matches!(
            encode(&Geometry::new(Vec::<Tixel>::new()), SetSilencer::default()),
            Err(Error::InvalidPayload(PayloadError::EmptyGeometry))
        ));
    }

    #[test]
    fn pattern_stm_writes_every_sample_into_one_bank_before_switching() {
        let geometry = geometry(1);
        let phases: Vec<_> = (0..3).map(|_| geometry.phase_buffer()).collect();
        let intensities: Vec<_> = (0..3).map(|_| geometry.intensity_buffer()).collect();
        let frames = encode(
            &geometry,
            PatternStm::new(
                divide(40),
                &phases,
                &intensities,
                PatternStmOption::default(),
            ),
        )
        .unwrap();
        let tags = tags(&frames);
        assert_eq!(tags.len(), 3 * 2 + 2);
        assert_eq!(tags[6], Tag::ArrayConfigPattern);
        assert_eq!(tags[7], Tag::ArrayChangePatternBank);
        let indices: Vec<u16> = (0..6)
            .map(|i| {
                let p = payload(&frames, i, 0);
                u16::from_le_bytes([p[2], p[3]])
            })
            .collect();
        assert_eq!(indices, vec![0, 0, 1, 1, 2, 2]);
        let config = payload(&frames, 6, 0);
        assert_eq!(u16::from_le_bytes([config[2], config[3]]), 40);
        assert_eq!(u16::from_le_bytes([config[4], config[5]]), 3);
    }

    #[test]
    fn pattern_stm_rejects_more_samples_than_the_buffer_holds() {
        let geometry = geometry(1);
        let phases: Vec<_> = (0..1025).map(|_| geometry.phase_buffer()).collect();
        let intensities: Vec<_> = (0..1025).map(|_| geometry.intensity_buffer()).collect();
        assert!(matches!(
            encode(
                &geometry,
                PatternStm::new(
                    divide(40),
                    &phases,
                    &intensities,
                    PatternStmOption::default()
                )
            ),
            Err(Error::InvalidPayload(PayloadError::PatternSizeOutOfRange {
                size: 1025
            }))
        ));
    }

    #[test]
    fn pattern_stm_rejects_mismatched_phase_and_intensity_lengths() {
        let geometry = geometry(1);
        let phases: Vec<_> = (0..3).map(|_| geometry.phase_buffer()).collect();
        let intensities: Vec<_> = (0..2).map(|_| geometry.intensity_buffer()).collect();
        assert!(matches!(
            encode(
                &geometry,
                PatternStm::new(
                    divide(40),
                    &phases,
                    &intensities,
                    PatternStmOption::default()
                )
            ),
            Err(Error::InvalidPayload(
                PayloadError::PatternStmLengthMismatch {
                    phases: 3,
                    intensities: 2
                }
            ))
        ));
    }

    #[test]
    fn pattern_stm_intensities_can_be_uniform_shared_or_per_sample() {
        let geometry = geometry(2);
        let phases: Vec<_> = (0..3).map(|_| geometry.phase_buffer()).collect();
        let shared = vec![vec![Intensity(0x42); Tixel::NUM_TRANSDUCERS]; 2];
        let per_sample = vec![shared.clone(); 3];
        let stm = |intensities: StmIntensity<'_>| {
            encode(
                &geometry,
                PatternStm::new(
                    divide(40),
                    &phases,
                    intensities,
                    PatternStmOption::default(),
                ),
            )
            .unwrap()
        };
        let expected = stm((&per_sample).into());
        for frames in [stm(Intensity(0x42).into()), stm((&shared).into())] {
            assert_eq!(tags(&frames), tags(&expected));
            for frame in 0..6 {
                for device in 0..2 {
                    assert_eq!(
                        payload(&frames, frame, device),
                        payload(&expected, frame, device)
                    );
                }
            }
        }
    }

    fn foci_stm(points: &[ControlPoints], divider: u16) -> FociStm<'_> {
        FociStm {
            config: divide(divider),
            points,
            option: FociStmOption::default(),
        }
    }

    fn line(n: usize) -> Vec<ControlPoints> {
        (0..n).map(|i| point(i as f32, 0.0, 150.0)).collect()
    }

    fn point(x: f32, y: f32, z: f32) -> ControlPoints {
        ControlPoints::from(crate::Point3::new(x, y, z))
    }

    fn completion(phase: Duration, intensity: Duration) -> SetSilencer {
        SetSilencer::new(FixedCompletionTime {
            phase,
            intensity,
            strict_mode: true,
        })
    }

    #[test]
    fn strict_silencer_rejects_a_pattern_that_steps_faster_than_the_phase_completion() {
        let points = line(20);
        assert!(matches!(
            encode(
                &geometry(1),
                (
                    completion(Duration::from_micros(750), Duration::from_micros(750)),
                    foci_stm(&points, 20),
                ),
            ),
            Err(Error::InvalidPayload(PayloadError::SilencerConstraint {
                axis: SilencerAxis::Intensity,
                completion_steps: 30,
                divider: 20,
            }))
        ));
    }

    #[test]
    fn strict_silencer_reports_the_phase_axis_when_only_the_phase_completion_is_too_long() {
        let points = line(20);
        assert!(matches!(
            encode(
                &geometry(1),
                (
                    completion(Duration::from_millis(1), Duration::from_micros(500)),
                    foci_stm(&points, 25),
                ),
            ),
            Err(Error::InvalidPayload(PayloadError::SilencerConstraint {
                axis: SilencerAxis::Phase,
                completion_steps: 40,
                divider: 25,
            }))
        ));
    }

    #[test]
    fn strict_silencer_rejects_a_modulation_that_steps_faster_than_the_intensity_completion() {
        let data = vec![0x80u8; 4];
        let encoded = |intensity| {
            encode(
                &geometry(1),
                (
                    completion(Duration::from_micros(250), intensity),
                    Modulation::new(freq_1k(), &data),
                ),
            )
        };
        assert!(encoded(Duration::from_millis(1)).is_ok());
        assert!(matches!(
            encoded(Duration::from_millis(2)),
            Err(Error::InvalidPayload(
                PayloadError::SilencerModulationConstraint {
                    completion_steps: 80,
                    divider: 40,
                }
            ))
        ));
    }

    #[test]
    fn a_held_pattern_leaves_the_silencer_unconstrained() {
        let geometry = geometry(1);
        let phases = geometry.phase_buffer();
        let intensities = geometry.intensity_buffer();
        let b = encode(
            &geometry,
            (
                completion(Duration::from_millis(1), Duration::from_millis(1)),
                Pattern::new(&phases, &intensities),
            ),
        );
        assert!(b.is_ok());
    }

    #[test]
    fn a_datagram_without_a_pattern_or_modulation_leaves_the_silencer_unconstrained() {
        let b = encode(
            &geometry(1),
            completion(Duration::from_millis(1), Duration::from_millis(1)),
        );
        assert!(b.is_ok());
    }

    #[test]
    fn an_update_rate_silencer_is_never_constrained() {
        let points = line(20);
        let b = encode(
            &geometry(1),
            (
                SetSilencer::new(FixedUpdateRate {
                    phase: NonZeroU16::new(256).unwrap(),
                    intensity: NonZeroU16::new(256).unwrap(),
                }),
                foci_stm(&points, 20),
            ),
        );
        assert!(b.is_ok());
    }

    #[test]
    fn opting_out_of_strict_mode_accepts_a_faster_pattern() {
        let points = line(20);
        let b = encode(
            &geometry(1),
            (
                SetSilencer::new(FixedCompletionTime {
                    phase: Duration::from_micros(750),
                    intensity: Duration::from_micros(750),
                    strict_mode: false,
                }),
                foci_stm(&points, 20),
            ),
        );
        assert!(b.is_ok());
    }

    #[test]
    fn foci_stm_configures_the_interpretation_then_writes_and_switches_bank() {
        let points = line(20);
        let frames = encode(&geometry(1), foci_stm(&points, 20)).unwrap();
        assert_eq!(
            tags(&frames),
            vec![
                Tag::ArrayConfigFociPattern,
                Tag::ArrayWritePatternFoci,
                Tag::ArrayWritePatternFoci,
                Tag::ArrayConfigPattern,
                Tag::ArrayChangePatternBank,
            ]
        );
        assert_eq!(
            frames.frame(1).unwrap().distribution(),
            Distribution::Broadcast
        );
        assert_eq!(&payload(&frames, 1, 0)[..4], &[0, 15, 0, 0]);
        assert_eq!(&payload(&frames, 2, 0)[..4], &[0, 5, 15, 0]);
        let config = payload(&frames, 3, 0);
        assert_eq!(u16::from_le_bytes([config[4], config[5]]), 20);
    }

    #[test]
    fn foci_stm_picks_the_smallest_coord_shift_the_geometry_needs() {
        let points = vec![point(0.0, 0.0, 150.0)];
        let p = payload(&encode(&geometry(1), foci_stm(&points, 20)).unwrap(), 0, 0);
        assert_eq!(p[0], 1);
        assert_eq!(p[1], 0);
        assert_eq!(u16::from_le_bytes([p[2], p[3]]), 21_760);
    }

    #[test]
    fn foci_stm_rejects_a_focus_further_than_the_widest_coord_shift() {
        let geometry = Geometry::new([
            Tixel::default(),
            Tixel::new(
                crate::Point3::new(0.0, 0.0, -1_000.0),
                crate::UnitQuaternion::identity(),
            ),
        ]);
        let points = vec![point(0.0, 0.0, 3_000.0)];
        assert!(matches!(
            encode(&geometry, foci_stm(&points, 20)),
            Err(Error::InvalidPayload(PayloadError::FociOutOfRange { .. }))
        ));
    }

    #[test]
    fn foci_stm_rejects_a_sample_that_carries_a_different_focus_count() {
        let points = vec![
            point(0.0, 0.0, 150.0),
            ControlPoints::new(
                [
                    ControlPoint::from(crate::Point3::new(0.0, 0.0, 150.0)),
                    ControlPoint::from(crate::Point3::new(10.0, 0.0, 150.0)),
                ],
                Intensity::MAX,
            ),
        ];
        assert!(matches!(
            encode(&geometry(1), foci_stm(&points, 20)),
            Err(Error::InvalidPayload(PayloadError::NumFociMismatch {
                index: 1,
                expected: 1,
                got: 2
            }))
        ));
    }

    #[test]
    fn config_foci_transducers_carries_one_lane_slot_per_lane_in_wire_order() {
        let geometry = geometry(1);
        let op = ConfigFociTransducers { block_id: 2 };
        let mut buf = BytesMut::new();
        op.encode(&geometry[0], &mut buf).unwrap();
        assert_eq!(buf.len(), 2 + 4 * 14 * 8);
        assert_eq!(&buf[..2], &[2, 0]);

        let decode = |raw: u64, shift: u32| {
            let v = ((raw >> shift) & 0x3_FFFF) as u32;
            if v & 0x2_0000 == 0 {
                v as i32
            } else {
                (v | 0xFFFC_0000) as i32
            }
        };
        for lane in 0..Tixel::LANES {
            for transducer in 0..Tixel::TRANSDUCERS_PER_BLOCK {
                let entry = 2 + (lane * Tixel::TRANSDUCERS_PER_BLOCK + transducer) * 8;
                let raw = u64::from_le_bytes(buf[entry..entry + 8].try_into().unwrap());
                let wire = lane * Tixel::TRANSDUCERS_PER_LANE + 14 + transducer;
                let expected = geometry[0].position(Tixel::grid_index(wire));
                assert_eq!(decode(raw, 0), (expected.x / 0.025).round() as i32);
                assert_eq!(decode(raw, 18), (expected.y / 0.025).round() as i32);
                assert_eq!(decode(raw, 36), (expected.z / 0.025).round() as i32);
                assert_eq!(raw >> 54, 0);
            }
        }
    }

    #[test]
    fn configure_foci_geometry_addresses_every_array_module() {
        let frames = encode(&geometry(2), ConfigureFociGeometry).unwrap();
        assert_eq!(frames.len(), Tixel::BLOCKS_PER_LANE);
        for (idx, frame) in frames.iter().enumerate() {
            assert_eq!(frame.datagrams()[0].tag, Tag::ArrayConfigFociTransducers);
            assert_eq!(frame.distribution(), Distribution::PerDevice);
            assert_eq!(frame.datagrams().len(), 2);
            assert_eq!(frame.datagrams()[0].payload()[0], idx as u8 + 1);
        }
    }

    #[test]
    fn write_foci_buffer_packs_the_intensity_into_the_first_focus_and_offsets_after_it() {
        let origin = crate::Point3::new(0.0, 0.0, 150.0);
        let points = vec![ControlPoints::new(
            [
                ControlPoint::from(origin),
                ControlPoint::new(origin, Phase(0x30)),
            ],
            Intensity(0x5A),
        )];
        let frames = encode(
            &geometry(1),
            WriteFociBuffer {
                bank: PatternBank::B0,
                start_index: 0,
                points: &points,
            },
        )
        .unwrap();
        let buf = payload(&frames, 0, 0);
        assert_eq!(buf.len(), 4 + 2 * 8);
        let first = u64::from_le_bytes(buf[4..12].try_into().unwrap());
        let second = u64::from_le_bytes(buf[12..20].try_into().unwrap());
        assert_eq!((first >> 54) as u8, 0x5A);
        assert_eq!((second >> 54) as u8, 0x30);
        assert_eq!((first >> 36) & 0x3_FFFF, 6000);
    }

    #[test]
    fn each_sends_a_nop_to_the_devices_it_does_not_assign() {
        let geometry = geometry(3);
        let data = vec![0x80u8; 4];
        let frames = encode(
            &geometry,
            crate::commands::each(|dev: &crate::Device| {
                (dev.idx() == 1).then(|| Modulation::new(freq_1k(), &data))
            }),
        )
        .unwrap();
        for frame in &frames {
            assert_eq!(frame.distribution(), Distribution::PerDevice);
            assert_eq!(frame.datagrams()[0].tag, Tag::Echo);
            assert!(frame.datagrams()[0].payload().is_empty());
            assert_ne!(frame.datagrams()[1].tag, Tag::Echo);
            assert_eq!(frame.datagrams()[2].tag, Tag::Echo);
        }
        assert_eq!(frames.len(), 3);
    }
}
