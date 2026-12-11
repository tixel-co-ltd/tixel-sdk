use anyhow::Result;

use tixel_rs::Controller;
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::{Interface, TransportOption};

#[tokio::main]
async fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let devices: usize = match args.next() {
        Some(s) => s.parse()?,
        None => 1,
    };
    let link = TransportOption {
        iface: Interface::from(args.next().as_deref()),
        ..Default::default()
    };

    let geometry = Geometry::new(vec![Tixel::default(); devices]);

    let client = Controller::open(&geometry, &link).await?;
    println!("devices: {}", client.num_devices());

    for (device, fw) in client.read_firmware_version().await?.iter().enumerate() {
        println!("device {device}: firmware version = {fw}");
    }

    for (device, info) in client.read_device_info().await?.iter().enumerate() {
        match info.bootloader_version {
            Some(v) => println!(
                "device {device}: serial number = {}, bootloader version = {v}",
                info.serial_number
            ),
            None => println!(
                "device {device}: serial number = {}, bootloader version = unknown",
                info.serial_number
            ),
        }
    }

    for (device, health) in client.heartbeat().await?.iter().enumerate() {
        match health {
            Ok(()) => println!("device {device}: ok"),
            Err(e) => println!("device {device}: {e}"),
        }
    }

    Ok(())
}
