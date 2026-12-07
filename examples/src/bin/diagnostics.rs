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

    for (unit, fw) in client.read_firmware_version().await?.iter().enumerate() {
        println!("unit {unit}: gateway firmware version = {fw}");
    }

    for (unit, versions) in client
        .read_array_firmware_version()
        .await?
        .into_iter()
        .enumerate()
    {
        for (dev, version) in versions.into_iter().enumerate() {
            println!("unit {unit} dev {dev}: array firmware version = {version}");
        }
    }

    println!("heartbeat (lane / device diagnostic):");
    for (unit, lanes) in client.heartbeat().await?.into_iter().enumerate() {
        for (lane, status) in lanes.iter().enumerate() {
            println!("  unit {unit} lane[{lane}] = {status}");
        }
    }

    println!("gateway fault snapshots (panic / HardFault counters):");
    for (unit, fault) in client.read_gateway_last_fault().await?.iter().enumerate() {
        if fault.has_fault() {
            println!("  unit {unit}: {fault}");
        } else {
            println!("  unit {unit}: clean");
        }
    }

    println!("array fault snapshots (panic / HardFault counters):");
    for (unit, lanes) in client.read_last_fault().await?.into_iter().enumerate() {
        for (lane, info) in lanes.iter().enumerate() {
            for (dev, fault) in info.devices.iter().enumerate() {
                if fault.has_fault() {
                    println!(
                        "  unit {unit} lane[{lane}] dev {dev}: {fault} (lane status {:?})",
                        info.status
                    );
                } else {
                    println!(
                        "  unit {unit} lane[{lane}] dev {dev}: clean (lane status {:?})",
                        info.status
                    );
                }
            }
        }
    }

    println!("array relay error statistics:");
    for (unit, lanes) in client.read_relay_diag().await?.into_iter().enumerate() {
        for (lane, info) in lanes.iter().enumerate() {
            for (dev, diag) in info.devices.iter().enumerate() {
                println!(
                    "  unit {unit} lane[{lane}] dev {dev}: {diag} (lane status {:?})",
                    info.status
                );
            }
        }
    }

    Ok(())
}
