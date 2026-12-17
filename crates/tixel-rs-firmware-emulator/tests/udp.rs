#![cfg(feature = "udp")]

use tixel_rs::geometry::{Geometry, Tixel};

use tixel_rs::commands::ReadFirmwareVersion;
use tixel_rs::{Client, Interface, TransportOption};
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
    let controller = Client::open(&geometry, &option).await.unwrap();

    assert_eq!(controller.units().len(), 2);
    assert_eq!(
        controller.send(ReadFirmwareVersion).await.unwrap(),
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
