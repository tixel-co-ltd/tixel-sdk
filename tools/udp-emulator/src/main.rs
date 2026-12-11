use anyhow::Result;
use clap::Parser;
use tixel_rs_firmware_emulator::UdpEmulator;

#[derive(Parser)]
#[command(
    about = "Serve emulated Tixel devices on [::1]; connect with the interface `loopback[:<port>]`"
)]
struct Args {
    #[arg(long, default_value_t = 1, help = "Number of devices in the chain")]
    devices: usize,
    #[arg(
        long,
        default_value_t = 34997,
        help = "Port that stands in for ff02::1"
    )]
    port: u16,
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let args = Args::parse();
    let emulator = UdpEmulator::bind(args.devices, args.port).await?;
    let port = emulator.port()?;
    let interface = if port == 34997 {
        "loopback".to_owned()
    } else {
        format!("loopback:{port}")
    };
    println!(
        "emulating {} device(s) on [::1]:{port} (device ports {:?}); connect with the interface `{interface}`, Ctrl+C to stop",
        args.devices,
        emulator.unit_ports()?
    );
    tokio::select! {
        result = emulator.run() => result?,
        result = tokio::signal::ctrl_c() => result?,
    }
    Ok(())
}
