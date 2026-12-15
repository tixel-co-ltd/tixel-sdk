use std::time::Duration;

use tixel_protocol::{
    ALL_NODES, ConfigPatternRequest, ErrorKind, GatewayConfigPayload, LANES_PER_UNIT,
    OUTPUT_MASK_UNIT_SIZE, PATTERN_DATA_SIZE, PatternBank, Tag, TixelHeader,
};
use tixel_rs::commands::{
    Modulation, Pattern, ReadDeviceInfo, ReadFirmwareVersion, SetSilencer, Synchronize, each,
};
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::instruction::ArrayReadDeviceInfo;
use tixel_rs::value::{Phase, SamplingConfig};
use tixel_rs::{Controller, Transport, TransportOption};
use tixel_rs_firmware_emulator::{
    Chain, Destination, Drive, EMULATOR_BOOTLOADER_VERSION, EMULATOR_FIRMWARE_VERSION,
    EmulatorTransport, PWE_TABLE_DEFAULT, unit_addr,
};
use zerocopy::{FromBytes, IntoBytes};

async fn open(units: usize) -> (Controller<EmulatorTransport>, EmulatorTransport) {
    let geometry = Geometry::new(vec![Tixel::default(); units]);
    let transport = EmulatorTransport::new(units);
    let controller =
        Controller::open_with(&geometry, transport.clone(), &TransportOption::default())
            .await
            .unwrap();
    (controller, transport)
}

#[tokio::test]
async fn a_controller_opens_a_chain_of_emulated_units() {
    let (controller, _) = open(3).await;

    assert_eq!(controller.units().len(), 3);
    for (index, entry) in controller.units().iter().enumerate() {
        assert_eq!(entry.unit_id as usize, index);
        assert_eq!(entry.addr, unit_addr(index));
    }
    assert_eq!(
        controller
            .send(ReadFirmwareVersion)
            .await
            .unwrap()
            .await
            .unwrap(),
        vec![EMULATOR_FIRMWARE_VERSION; 3]
    );
}

#[tokio::test]
async fn device_info_reports_a_distinct_serial_and_the_bootloader_version_per_device() {
    let (controller, _) = open(3).await;
    let infos = controller
        .send(ReadDeviceInfo)
        .await
        .unwrap()
        .await
        .unwrap();
    assert_eq!(infos.len(), 3);
    for (index, info) in infos.iter().enumerate() {
        assert_eq!(info.bootloader_version, Some(EMULATOR_BOOTLOADER_VERSION));
        assert_eq!(info.serial_number.0[..5], *b"TXEMU");
        assert_eq!(info.serial_number.0[8..], (index as u32).to_le_bytes());
    }

    let blocks = controller
        .send(ArrayReadDeviceInfo)
        .await
        .unwrap()
        .await
        .unwrap();
    let uid = blocks[2][1].blocks[3].body.uid;
    assert_eq!(uid[..4], 2u32.to_le_bytes());
    assert_eq!(uid[4..], 8u32.to_le_bytes());
}

#[tokio::test]
async fn a_geometry_larger_than_the_chain_is_rejected() {
    let geometry = Geometry::new(vec![Tixel::default(); 2]);
    let opened = Controller::open_with(
        &geometry,
        EmulatorTransport::new(1),
        &TransportOption::default(),
    )
    .await;
    assert!(opened.is_err());
}

#[tokio::test]
async fn a_uniform_pattern_reaches_every_transducer() {
    let (controller, transport) = open(2).await;
    let geometry = controller.geometry().clone();
    let mut phases = geometry.phase_buffer();
    phases.iter_mut().flatten().for_each(|p| *p = Phase(0x40));
    let intensities = geometry.intensity_buffer();
    let modulation = vec![0xFF; 10];
    controller
        .send((
            SetSilencer::disable(),
            Pattern::new(&phases, &intensities),
            Modulation::new(SamplingConfig::FREQ_4K, &modulation),
        ))
        .await
        .unwrap()
        .await
        .unwrap();

    transport.advance(Duration::from_micros(250), |_| {});
    transport.with_chain(|chain| {
        for unit in chain.units() {
            for block in unit.blocks() {
                assert!(block.output().iter().all(|drive| *drive
                    == Drive {
                        phase: 0x40,
                        pulse_width: PWE_TABLE_DEFAULT[255]
                    }));
            }
        }
    });
}

#[tokio::test]
async fn each_drives_only_the_assigned_unit() {
    let (controller, transport) = open(2).await;
    let geometry = controller.geometry().clone();
    let mut phases = geometry.phase_buffer();
    phases.iter_mut().flatten().for_each(|p| *p = Phase(0x40));
    let intensities = geometry.intensity_buffer();
    let modulation = vec![0xFF; 10];
    controller
        .send((
            SetSilencer::disable(),
            Modulation::new(SamplingConfig::FREQ_4K, &modulation),
            each(|dev: &tixel_rs::Device| {
                (dev.idx() == 1).then(|| Pattern::new(&phases, &intensities))
            }),
        ))
        .await
        .unwrap()
        .await
        .unwrap();

    transport.advance(Duration::from_micros(250), |_| {});
    transport.with_chain(|chain| {
        let lit: Vec<bool> = chain
            .units()
            .iter()
            .map(|unit| {
                unit.blocks()
                    .iter()
                    .all(|block| block.output().iter().all(|drive| drive.pulse_width != 0))
            })
            .collect();
        assert_eq!(lit, vec![false, true]);
    });
}

#[tokio::test]
async fn the_realign_sequence_completes() {
    let (controller, transport) = open(2).await;
    transport.advance(Duration::from_millis(1), |_| {});
    controller.send(Synchronize).await.unwrap().await.unwrap();
    transport.with_chain(|chain| {
        let waves = chain.units()[0].blocks()[0].wave_count();
        assert!(waves < 40_000, "{waves}");
    });
}

fn frame(tag: Tag, payload: &[u8]) -> Vec<u8> {
    [TixelHeader::new(7, tag).as_bytes(), payload].concat()
}

fn enumerate(units: usize) -> Chain {
    let mut chain = Chain::new(units);
    for unit in 0..units {
        assert_eq!(
            chain
                .handle(Destination::All, &frame(Tag::Discover, &[]))
                .len(),
            1
        );
        chain.handle(
            Destination::Unit(unit),
            &frame(Tag::AssignId, &[unit as u8]),
        );
        chain.handle(Destination::Unit(unit), &frame(Tag::UnblockDownstream, &[]));
    }
    chain
}

fn error_of(chain: &mut Chain, tag: Tag, payload: &[u8]) -> ErrorKind {
    let replies = chain.handle(Destination::Unit(0), &frame(tag, payload));
    let (header, _) = TixelHeader::read_from_prefix(&replies[0].1).unwrap();
    header.error()
}

#[test]
fn downstream_blocking_lets_only_the_first_unassigned_unit_answer_discover() {
    let mut chain = Chain::new(3);
    let replies = chain.handle(Destination::All, &frame(Tag::Discover, &[]));
    assert_eq!(replies.iter().map(|r| r.0).collect::<Vec<_>>(), vec![0]);
    assert!(
        chain
            .handle(Destination::Unit(1), &frame(Tag::Echo, &[]))
            .is_empty()
    );
}

#[test]
fn unassigned_units_ignore_array_commands() {
    let mut chain = Chain::new(1);
    assert!(
        chain
            .handle(Destination::Unit(0), &frame(Tag::ArrayClear, &[]))
            .is_empty()
    );
}

#[test]
fn invalid_requests_return_the_specified_error_kind() {
    let mut chain = enumerate(1);
    let config = |bank: u8, size: u16| {
        let mut out = ConfigPatternRequest {
            bank: PatternBank::B0,
            reserved: 0,
            divider: 0.into(),
            size: size.into(),
            rep: 0.into(),
        }
        .as_bytes()
        .to_vec();
        out[0] = bank;
        out
    };
    let lanes = LANES_PER_UNIT * PATTERN_DATA_SIZE;
    let cases: Vec<(Tag, Vec<u8>, ErrorKind)> = vec![
        (
            Tag::ArrayConfigPattern,
            config(2, 1),
            ErrorKind::InvalidBank,
        ),
        (
            Tag::ArrayConfigPattern,
            config(0, 0),
            ErrorKind::InvalidSize,
        ),
        (
            Tag::ArrayConfigPattern,
            config(0, 1025),
            ErrorKind::InvalidSize,
        ),
        (
            Tag::ArrayConfigPattern,
            vec![0; 3],
            ErrorKind::InvalidPacketSize,
        ),
        (
            Tag::ArrayChangePatternBank,
            vec![0, 3],
            ErrorKind::InvalidTransitionMode,
        ),
        (
            Tag::ArrayChangeModulationBank,
            vec![2, 0],
            ErrorKind::InvalidBank,
        ),
        (
            Tag::ArrayWritePatternPhase,
            vec![0; 4 + lanes - 1],
            ErrorKind::InvalidPacketSize,
        ),
        (
            Tag::ArrayWritePatternPhase,
            [&[0u8, 0, 0x00, 0x04][..], &vec![0; lanes]].concat(),
            ErrorKind::InvalidSampleIndex,
        ),
        (
            Tag::ArrayWriteOutputMask,
            vec![0; OUTPUT_MASK_UNIT_SIZE + 1],
            ErrorKind::InvalidPacketSize,
        ),
        (
            Tag::ArrayConfigFociPattern,
            vec![0, 0, 1, 0],
            ErrorKind::InvalidFociCount,
        ),
        (
            Tag::ArrayConfigFociPattern,
            vec![1, 3, 1, 0],
            ErrorKind::InvalidCoordShift,
        ),
        (
            Tag::ArrayConfigFociPattern,
            vec![1, 0, 0, 0],
            ErrorKind::InvalidSoundSpeed,
        ),
        (
            Tag::ArrayWritePatternFoci,
            vec![0, 1, 0, 0],
            ErrorKind::InvalidPacketSize,
        ),
        (
            Tag::ArrayWritePatternFoci,
            [&[2u8, 1, 0, 0][..], &[0; 8]].concat(),
            ErrorKind::InvalidBank,
        ),
        (
            Tag::ArrayWritePatternFoci,
            [&[0u8, 1, 0, 0][..], &[0; 72]].concat(),
            ErrorKind::InvalidFociCount,
        ),
        (
            Tag::ArrayWritePatternFoci,
            [&[0u8, 1, 0, 0][..], &[0; 8]].concat(),
            ErrorKind::FociNotConfigured,
        ),
        (
            Tag::ArrayWritePulseWidthBuf,
            [&[0u8, 0, 0, 0, 0, 1][..], &[0; 256]].concat(),
            ErrorKind::InvalidPacketSize,
        ),
        (
            Tag::ArrayWritePulseWidthBuf,
            [&[1u8, 0, 0, 0, 0, 1][..], &[0; 256]].concat(),
            ErrorKind::InvalidBufferOffset,
        ),
        (
            Tag::ArrayWriteModulationBuf,
            [&[0u8, 0, 0, 0, 141, 0][..], &[0; 141]].concat(),
            ErrorKind::InvalidPacketSize,
        ),
        (
            Tag::ArrayFlashFirmware,
            vec![],
            ErrorKind::InvalidPacketSize,
        ),
        (
            Tag::GatewayCheckFirmwareBuf,
            vec![],
            ErrorKind::InvalidPacketSize,
        ),
        (Tag::AssignId, vec![], ErrorKind::InvalidPacketSize),
        (
            Tag::ArrayConfigFociTransducers,
            vec![6; 2 + 448],
            ErrorKind::InvalidBlockId,
        ),
        (
            Tag::ArrayConfigSilencer,
            vec![2, 0, 1, 0, 1, 0],
            ErrorKind::InvalidSilencerMode,
        ),
        (
            Tag::ArrayConfigSilencer,
            vec![0, 2, 1, 0, 1, 0],
            ErrorKind::InvalidSilencerMode,
        ),
        (
            Tag::ArrayConfigSilencer,
            vec![0, 0, 0, 0, 1, 0],
            ErrorKind::InvalidSilencerValue,
        ),
        (
            Tag::ArrayConfigModulation,
            vec![0, 0, 0x01, 0x10, 1, 0, 0, 0],
            ErrorKind::InvalidSize,
        ),
        (
            Tag::ArrayWriteModulationBuf,
            vec![0x00, 0x20, 0, 0, 1, 0, 0],
            ErrorKind::InvalidBufferOffset,
        ),
        (
            Tag::ArrayWritePulseWidthBuf,
            vec![0, 0, 0, 0, 1, 0, 129],
            ErrorKind::InvalidPulseWidth,
        ),
        (Tag::ArrayClearDiag, vec![0], ErrorKind::InvalidDiagTarget),
        (Tag::ArrayClearDiag, vec![8], ErrorKind::InvalidDiagTarget),
        (Tag::ArrayEcho, vec![0; 145], ErrorKind::InvalidPacketSize),
        (
            Tag::ArrayRestorePhaseCorrection,
            vec![],
            ErrorKind::PhaseCorrectionNotStored,
        ),
        (Tag::EnableSyncAt, vec![0; 16], ErrorKind::InvalidSyncTime),
        (
            Tag::GatewaySetConfig,
            vec![0; 47],
            ErrorKind::InvalidPacketSize,
        ),
        (Tag::GatewaySetConfig, vec![0; 48], ErrorKind::InvalidConfig),
        (Tag::InternalDiag, vec![], ErrorKind::NotSupportedTag),
    ];
    for (tag, payload, expected) in cases {
        assert_eq!(error_of(&mut chain, tag, &payload), expected, "{tag:?}");
    }
}

#[test]
fn an_unknown_tag_is_answered_with_not_supported_on_unicast_and_dropped_on_broadcast() {
    let mut chain = enumerate(1);
    let request = [&[1u8, 0, 0xA3, 1][..], &[9, 9]].concat();
    let replies = chain.handle(Destination::Unit(0), &request);
    assert_eq!(
        replies[0].1,
        vec![1, 0, 0xA3, u8::from(ErrorKind::NotSupportedTag)]
    );
    assert!(chain.handle(Destination::All, &request).is_empty());
}

#[test]
fn a_reboot_drops_the_watchdog_lock_and_the_unit_id() {
    let mut chain = enumerate(1);
    let mut config = GatewayConfigPayload::DEFAULT;
    config.watchdog_timeout_ms = 7000.into();
    let set = |chain: &mut Chain, config: &GatewayConfigPayload| {
        error_of(chain, Tag::GatewaySetConfig, config.as_bytes())
    };
    assert_eq!(set(&mut chain, &config), ErrorKind::NoError);
    let unlocked = GatewayConfigPayload::DEFAULT;
    assert_eq!(set(&mut chain, &unlocked), ErrorKind::InvalidConfig);

    assert!(
        chain
            .handle(Destination::All, &frame(Tag::GatewayReboot, &[]))
            .is_empty()
    );
    chain.handle(Destination::Unit(0), &frame(Tag::GatewayReboot, &[]));
    assert_eq!(chain.units()[0].unit_id(), None);
    chain.handle(Destination::All, &frame(Tag::Discover, &[]));
    chain.handle(Destination::Unit(0), &frame(Tag::AssignId, &[0]));
    assert_eq!(set(&mut chain, &unlocked), ErrorKind::NoError);
}

#[test]
fn unblock_downstream_ignores_broadcast() {
    let mut chain = Chain::new(2);
    chain.handle(Destination::Unit(0), &frame(Tag::AssignId, &[0]));
    assert!(
        chain
            .handle(Destination::All, &frame(Tag::UnblockDownstream, &[]))
            .is_empty()
    );
    assert!(chain.units()[0].is_blocking_downstream());
}

#[test]
fn the_transport_routes_broadcast_and_unicast_by_address() {
    let transport = EmulatorTransport::new(1);
    let run = |dst, tag| {
        let datagram = frame(tag, &[]);
        let mut future = std::pin::pin!(transport.send_to(dst, &datagram));
        let waker = std::task::Waker::noop();
        assert!(
            future
                .as_mut()
                .poll(&mut std::task::Context::from_waker(waker))
                .is_ready()
        );
    };
    run(
        std::net::SocketAddrV6::new(ALL_NODES, 34997, 0, 0),
        Tag::Discover,
    );
    let mut buf = [0u8; 64];
    let (len, src, _) = transport.try_recv_from(&mut buf).unwrap().unwrap();
    assert_eq!(len, 4);
    assert_eq!(*src.ip(), unit_addr(0));
}
