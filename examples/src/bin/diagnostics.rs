use anyhow::Result;

use tixel_rs::Controller;
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::{Interface, TransportOption};

#[tokio::main]
async fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let units: usize = match args.next() {
        Some(s) => s.parse()?,
        None => 1,
    };
    let link = TransportOption {
        iface: Interface::from(args.next().as_deref()),
        ..Default::default()
    };

    let geometry = Geometry::new(vec![Tixel::default(); units]);

    let client = Controller::open(&geometry, &link).await?;
    println!("devices: {}", client.num_devices());

    println!("enumeration table (index / unit_id / address):");
    for (index, entry) in client.units().iter().enumerate() {
        println!(
            "  [{index}] unit_id = {} addr = {}",
            entry.unit_id, entry.addr
        );
    }

    for (device, fw) in client.read_firmware_version().await?.iter().enumerate() {
        println!("device {device}: firmware version = {fw}");
    }

    for (device, health) in client.heartbeat().await?.iter().enumerate() {
        match health {
            Ok(()) => println!("device {device}: ok"),
            Err(e) => println!("device {device}: {e}"),
        }
    }

    Ok(())
}
