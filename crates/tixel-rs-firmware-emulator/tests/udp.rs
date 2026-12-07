#![cfg(feature = "udp")]

use std::time::Duration;
use tixel_rs::geometry::{Geometry, Tixel};

use tixel_rs::commands::SetSilencer;
use tixel_rs::{Client, Controller, Frames, Interface, TransportOption};
use tixel_rs_firmware_emulator::{EMULATOR_FIRMWARE_VERSION, UdpEmulator};

#[tokio::test]
async fn a_controller_opens_an_emulator_over_loopback_udp() {
    let emulator = UdpEmulator::bind(2, 0).await.unwrap();
    let port = emulator.port().unwrap();
    let chain = emulator.chain();
    tokio::spawn(async move { emulator.run().await });

    let geometry = Geometry::new(vec![Tixel::default(); 2]);
    let option = TransportOption {
        iface: Interface::Loopback(port),
        ..TransportOption::default()
    };
    let controller = Controller::open(&geometry, &option).await.unwrap();

    assert_eq!(controller.units().len(), 2);
    assert_eq!(
        controller.read_firmware_version().await.unwrap(),
        vec![EMULATOR_FIRMWARE_VERSION; 2]
    );
    assert!(
        chain
            .lock()
            .unwrap()
            .units()
            .iter()
            .all(|unit| unit.unit_id().is_some())
    );
}

async fn next_msg_id(controller: &Controller, geometry: &Geometry) -> u16 {
    let frames = Frames::encode(geometry, SetSilencer::default()).unwrap();
    let msg_id = controller
        .send_frame(frames.frame(0).unwrap())
        .await
        .unwrap();
    controller.collect(msg_id).await.unwrap();
    msg_id
}

#[tokio::test]
async fn a_client_sends_heartbeats_until_it_is_dropped() {
    let emulator = UdpEmulator::bind(2, 0).await.unwrap();
    let port = emulator.port().unwrap();
    tokio::spawn(async move { emulator.run().await });

    let geometry = Geometry::new(vec![Tixel::default(); 2]);
    let option = TransportOption {
        iface: Interface::Loopback(port),
        heartbeat_interval: Some(Duration::from_millis(10)),
        ..TransportOption::default()
    };
    let client = Client::open(&geometry, &option).await.unwrap();
    let controller = client.controller().clone();

    let before = next_msg_id(&controller, &geometry).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    let after = next_msg_id(&controller, &geometry).await;
    assert!(after.wrapping_sub(before) > 3);

    drop(client);
    tokio::time::sleep(Duration::from_millis(30)).await;
    let stopped = next_msg_id(&controller, &geometry).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(
        next_msg_id(&controller, &geometry).await,
        stopped.wrapping_add(1)
    );
}
