use anyhow::Result;

use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::{Controller, TransportOption};

#[tokio::main(flavor = "multi_thread")]
async fn main() -> Result<()> {
    let geometry = Geometry::new(vec![Tixel::default()]);
    let controller = Controller::open(&geometry, &TransportOption::default()).await?;

    // ANCHOR: units
    for (index, entry) in controller.units().iter().enumerate() {
        println!(
            "[{index}] unit_id = {} addr = {}",
            entry.unit_id, entry.addr
        );
    }
    // ANCHOR_END: units

    // ANCHOR: version
    let gateway = controller.read_firmware_version().await?;
    for (unit, fw) in gateway.iter().enumerate() {
        println!("unit {unit}: gateway = {fw}");
    }
    let array = controller.read_array_firmware_version().await?;
    for (unit, devices) in array.iter().enumerate() {
        for (dev, fw) in devices.iter().enumerate() {
            println!("unit {unit} dev {dev}: array = {fw}");
        }
    }
    // ANCHOR_END: version

    // ANCHOR: heartbeat
    let heartbeat = controller.heartbeat().await?;
    for (unit, lanes) in heartbeat.iter().enumerate() {
        for (lane, status) in lanes.iter().enumerate() {
            println!("unit {unit} lane[{lane}] = {status}");
        }
    }
    // ANCHOR_END: heartbeat

    // ANCHOR: fault
    let gateway = controller.read_gateway_last_fault().await?;
    for (unit, fault) in gateway.iter().enumerate() {
        if fault.has_fault() {
            println!("unit {unit}: {fault}");
        }
    }
    let array = controller.read_last_fault().await?;
    for (unit, lanes) in array.iter().enumerate() {
        for (lane, info) in lanes.iter().enumerate() {
            for (dev, fault) in info.devices.iter().enumerate() {
                if fault.has_fault() {
                    println!("unit {unit} lane[{lane}] dev {dev}: {fault}");
                }
            }
        }
    }
    // ANCHOR_END: fault

    // ANCHOR: relay
    let relay = controller.read_relay_diag().await?;
    for (unit, lanes) in relay.iter().enumerate() {
        for (lane, info) in lanes.iter().enumerate() {
            for (dev, diag) in info.devices.iter().enumerate() {
                println!("unit {unit} lane[{lane}] dev {dev}: {diag}");
            }
        }
    }
    // ANCHOR_END: relay

    Ok(())
}
