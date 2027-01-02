mod array;
mod gateway;
mod open;
mod report;
mod retry;

use std::{num::NonZeroUsize, path::PathBuf, process::ExitCode, time::Duration};

use anyhow::{Context, Result};

use clap::{Parser, Subcommand};
use tixel_firmware_bundle::FirmwareBundle;
use tixel_rs::{FirmwareVersion, Interface};

use crate::report::log;

const SEND_TIMEOUT: Duration = Duration::from_millis(1500);
const UPDATE_FIRMWARE_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Parser)]
#[command(name = "tixel firmware updater")]
#[command(bin_name = "tixel-firmware-updater")]
#[command(about = "tixel-firmware updater tool")]
struct Cli {
    #[command(subcommand)]
    cmd: TopCmd,
}

#[derive(Subcommand)]
enum TopCmd {
    Local {
        #[arg(help = "Path to the local firmware file")]
        path: PathBuf,
        #[arg(long, help = "Number of devices to update")]
        devices: NonZeroUsize,
        #[arg(
            long,
            default_value_t = false,
            help = "Force update even if version already matches"
        )]
        force: bool,
    },
}

#[tokio::main]
async fn main() -> ExitCode {
    match run_cli(Cli::parse()).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            log!("Error: {e:?}");
            if let Some(path) = report::path() {
                log!("Full log: {}", path.display());
            }
            ExitCode::FAILURE
        }
    }
}

async fn run_cli(args: Cli) -> Result<()> {
    report::init().context("failed to create the log file")?;
    match args.cmd {
        TopCmd::Local {
            path,
            devices,
            force,
        } => update(path, devices, force).await,
    }
}

pub async fn update(path: PathBuf, devices: NonZeroUsize, force: bool) -> Result<()> {
    let bundle = std::fs::read(&path)?;
    let bundle = serde_json::from_slice::<FirmwareBundle>(&bundle)?;

    if !bundle.verify() {
        anyhow::bail!("Firmware bundle verification failed: CRC mismatch");
    }

    let version = parse_version_triple(&bundle.version)?;

    log!("Updating to {} (built {})", bundle.version, bundle.built_at);

    let iface = Interface::Auto;
    array::update_array(&iface, devices, version, &bundle.array, force).await?;
    gateway::update_gateway(iface, devices, version, &bundle.gateway, force).await?;

    log!("Update finished.");
    if let Some(path) = report::path() {
        log!("Full log: {}", path.display());
    }

    Ok(())
}

fn parse_version_triple(s: &str) -> anyhow::Result<FirmwareVersion> {
    let parts: Vec<_> = s.split('.').collect();
    if parts.len() != 3 {
        anyhow::bail!("expected MAJOR.MINOR.PATCH, got {s:?}");
    }
    let major: u8 = parts[0].parse()?;
    let minor: u8 = parts[1].parse()?;
    let patch: u16 = parts[2].parse()?;

    Ok(FirmwareVersion {
        major,
        minor,
        patch,
    })
}
