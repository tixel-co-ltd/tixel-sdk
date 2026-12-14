mod release;
mod report;

use std::future::Future;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use bytes::Bytes;
use clap::Parser;
use crc::{CRC_32_ISCSI, Crc};
use tixel_firmware_bundle::{FirmwareBundle, FirmwareSection, VersionTriple};
use tixel_rs::instruction::Instruction;
use tixel_rs::value::{LoopBehavior, PatternBank};
use tixel_rs::{Controller, Geometry, geometry::Tixel, instruction};
use tixel_rs::{Interface, Transport, TransportOption};
use tixel_rs_core::protocol::FirmwareVersion;

use report::log;

const FIRMWARE_BUF_SIZE: usize = 4 * 1024;
const PAD_BYTE: u8 = 0xFF;
const CHUNK_CRC32: Crc<u32> = Crc::<u32>::new(&CRC_32_ISCSI);

const SEND_TIMEOUT: Duration = Duration::from_millis(1500);
const ARRAY_FLASH_TIMEOUT: Duration = Duration::from_secs(10);
const ARRAY_INIT_TIMEOUT: Duration = Duration::from_secs(10);
const RETRY_COUNT: usize = 5;
const LEGACY_SAFE_SILENCE_DIVIDER: u16 = 10;
const RETRY_DELAY_BASE: Duration = Duration::from_millis(100);
const RETRY_DELAY_MAX: Duration = Duration::from_secs(2);
const CHUNK_RETRY_COUNT: usize = 3;
const CHUNK_RETRY_DELAY: Duration = Duration::from_secs(1);
const DRIVE_SETTLE_DELAY: Duration = Duration::from_millis(50);
const UPDATE_FIRMWARE_TIMEOUT: Duration = Duration::from_secs(60);
const GATEWAY_FLASH_TIMEOUT: Duration = Duration::from_secs(5);
const ARRAY_REVERT_WAIT: Duration = Duration::from_secs(10);
const RESTART_WEIGHT: u64 = 10;
const ARRAY_FIXED_STEPS: u64 = 3 + RESTART_WEIGHT;

fn retry_delay(attempt: usize) -> Duration {
    (RETRY_DELAY_BASE * 2u32.saturating_pow(attempt as u32)).min(RETRY_DELAY_MAX)
}

async fn send_with_retry<L, I>(
    driver: &Controller<L>,
    make_instruction: impl Fn() -> I,
    timeout: Duration,
    label: &str,
) -> Result<Vec<<<I as Instruction>::Response as tixel_rs::instruction::Response>::Output>>
where
    L: Transport,
    I: Instruction,
{
    retry(label, || driver.request(make_instruction(), timeout)).await
}

async fn retry<O, F>(label: &str, mut send: impl FnMut() -> F) -> Result<O>
where
    F: Future<Output = Result<O, tixel_rs::Error>>,
{
    let mut last_err: Option<tixel_rs::Error> = None;
    for attempt in 0..=RETRY_COUNT {
        match send().await {
            Ok(out) => return Ok(out),
            Err(e) => {
                let code = match &e {
                    tixel_rs::Error::DeviceError { wire, .. } => {
                        format!(" (code {:#04x})", u8::from(*wire))
                    }
                    _ => String::new(),
                };
                log!(
                    "  [{label}] attempt {}/{} failed: {e}{code}",
                    attempt + 1,
                    RETRY_COUNT + 1,
                );
                last_err = Some(e);
                if attempt < RETRY_COUNT {
                    tokio::time::sleep(retry_delay(attempt)).await;
                }
            }
        }
    }
    Err(anyhow!(
        "could not {label} after {} attempts: {}",
        RETRY_COUNT + 1,
        last_err.expect("retry loop must have produced an error")
    ))
}

#[derive(Parser)]
#[command(name = "tixel-firmware-updater", about = "Tixel firmware updater")]
struct Cli {
    /// Path to the firmware bundle file (.txlfw)
    #[arg(required_unless_present_any = ["version", "list"], conflicts_with = "version")]
    bundle: Option<PathBuf>,

    #[arg(
        long,
        help = "Download this firmware release (e.g. 0.1.0) from GitHub instead of a local bundle"
    )]
    version: Option<String>,

    #[arg(
        long,
        requires = "version",
        help = "Download the release again even if it is cached"
    )]
    force_download: bool,

    #[arg(
        long,
        exclusive = true,
        help = "Print the firmware versions released on GitHub, newest first"
    )]
    list: bool,

    /// Network interface name (e.g. enp7s0). Autodetected when omitted.
    #[arg(long)]
    interface: Option<String>,

    /// Number of devices on the chain.
    #[arg(long, default_value_t = 1)]
    devices: usize,

    /// Force update even if version already matches.
    #[arg(long, default_value_t = false)]
    force: bool,

    /// Restart only this device (counted from 0) into the new firmware at the end of the update.
    /// Every device still receives the new firmware, but the others keep running their current
    /// firmware until they restart.
    #[arg(long)]
    device: Option<usize>,

    /// Only print the bundle version and the version every device runs now; update nothing.
    #[arg(long, conflicts_with_all = ["force", "device"])]
    check: bool,
}

#[tokio::main]
async fn main() -> ExitCode {
    match run_cli(Cli::parse()).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            report::println(format_args!("Error: {e:?}"));
            if let Some(path) = report::path() {
                eprintln!("Full log: {}", path.display());
            }
            ExitCode::FAILURE
        }
    }
}

async fn run_cli(args: Cli) -> Result<()> {
    if args.list {
        for version in release::list()? {
            println!("{version}");
        }
        return Ok(());
    }
    if let Some(device) = args.device
        && device >= args.devices
    {
        bail!(
            "--device {device} is out of range for a chain of {} device(s)",
            args.devices
        );
    }
    let path = match (args.bundle, args.version) {
        (Some(path), _) => path,
        (None, Some(version)) => release::fetch(&version, args.force_download)?,
        (None, None) => bail!("a bundle path or --version is required"),
    };
    if !args.check {
        report::init().context("failed to create the log file")?;
    }
    let bundle = FirmwareBundle::read(
        std::fs::File::open(&path)
            .with_context(|| format!("failed to open firmware bundle: {}", path.display()))?,
    )
    .with_context(|| format!("failed to parse firmware bundle: {}", path.display()))?;

    log!(
        "Loaded bundle {}: built_at=\"{}\"",
        path.display(),
        bundle.built_at
    );

    let option = TransportOption {
        iface: Interface::from(args.interface.as_deref()),
        init_on_open: false,
        ..Default::default()
    };
    let geometry = Geometry::new(vec![Tixel::default(); args.devices]);
    let open = || async {
        Controller::open(&geometry, &option)
            .await
            .context("failed to connect to the devices")
    };

    if args.check {
        return check(&open().await?, &bundle).await;
    }

    report::println(format_args!(
        "Updating to {} (built {})",
        bundle_version(&bundle)?,
        report::built_at(&bundle.built_at)
    ));
    run(open, &bundle, args.force, args.device).await?;
    report::println(format_args!(
        "Update finished. Full log: {}",
        report::path().unwrap_or_default().display()
    ));
    Ok(())
}

async fn run<L, O, F>(
    open: O,
    bundle: &FirmwareBundle,
    force: bool,
    only_unit: Option<usize>,
) -> Result<()>
where
    L: Transport,
    O: Fn() -> F,
    F: Future<Output = Result<Controller<L>>>,
{
    report::status("Connecting to the devices");
    let driver = open().await?;

    let units = driver.units().len() as u64;
    if let Some(section) = &bundle.array {
        report::add_total(ARRAY_FIXED_STEPS + chunks(section));
    }
    if let Some(section) = &bundle.gateway {
        let restarts = only_unit.map_or(units, |_| 1);
        report::add_total(1 + RESTART_WEIGHT * (units + restarts) + chunks(section));
    }

    if let Some(section) = &bundle.array {
        update_array(&driver, section, force).await?;
    } else {
        log!("Step 1/2: not part of this bundle; skipping it.");
    }

    if let Some(section) = &bundle.gateway {
        update_gateway(driver, &open, section, force, only_unit).await?;
    } else {
        log!("Step 2/2: not part of this bundle; skipping it.");
    }

    Ok(())
}

fn chunks(section: &FirmwareSection) -> u64 {
    section.binary.len().div_ceil(FIRMWARE_BUF_SIZE) as u64
}

fn all_match<'a>(
    mut versions: impl Iterator<Item = &'a FirmwareVersion>,
    target: VersionTriple,
) -> bool {
    versions.all(|v| triple_eq(*v, target))
}

fn folded<'a>(versions: impl IntoIterator<Item = &'a FirmwareVersion>) -> String {
    let mut versions = versions.into_iter();
    match versions.next() {
        Some(first) if versions.all(|v| v == first) => first.to_string(),
        _ => "mixed".to_string(),
    }
}

fn bundle_version(bundle: &FirmwareBundle) -> Result<FirmwareVersion> {
    let mut versions = [&bundle.gateway, &bundle.array]
        .into_iter()
        .flatten()
        .map(|section| section.version);
    let Some(version) = versions.next() else {
        bail!("the bundle contains no firmware");
    };
    if versions.any(|v| v != version) {
        bail!("the bundle is inconsistent: it carries more than one firmware version");
    }
    Ok(version.into())
}

async fn check<L: Transport>(driver: &Controller<L>, bundle: &FirmwareBundle) -> Result<()> {
    println!("bundle = {}", bundle_version(bundle)?);
    println!("built_at = {}", report::built_at(&bundle.built_at));
    let mut devices = vec![Vec::new(); driver.units().len()];
    if bundle.gateway.is_some() {
        let current = send_with_retry(
            driver,
            || instruction::ReadFirmwareVersion,
            SEND_TIMEOUT,
            "read the current versions",
        )
        .await?;
        for (versions, v) in devices.iter_mut().zip(current) {
            versions.push(v);
        }
    }
    if bundle.array.is_some() {
        send_with_retry(
            driver,
            || instruction::ArrayInit,
            ARRAY_INIT_TIMEOUT,
            "connect to the devices",
        )
        .await?;
        let current = send_with_retry(
            driver,
            || instruction::ArrayReadFirmwareVersion,
            SEND_TIMEOUT,
            "read the current versions",
        )
        .await?;
        for (versions, v) in devices.iter_mut().zip(current) {
            versions.extend(v);
        }
    }
    for (idx, versions) in devices.iter().enumerate() {
        println!("device {idx}: now = {}", folded(versions));
    }
    Ok(())
}

async fn update_array<L: Transport>(
    driver: &Controller<L>,
    section: &FirmwareSection,
    force: bool,
) -> Result<()> {
    let target_version: FirmwareVersion = section.version.into();
    log!("Step 1/2: target version {target_version}");

    report::status("Step 1/2: connecting to the devices");
    send_with_retry(
        driver,
        || instruction::ArrayInit,
        ARRAY_INIT_TIMEOUT,
        "connect to the devices",
    )
    .await?;

    let current = send_with_retry(
        driver,
        || instruction::ArrayReadFirmwareVersion,
        SEND_TIMEOUT,
        "read the current versions",
    )
    .await?;
    for (idx, versions) in current.iter().enumerate() {
        log!("  device {idx}: now = {}", folded(versions));
    }
    report::advance(1);

    let already_up_to_date = all_match(current.iter().flatten(), section.version);
    if !already_up_to_date {
        revert_arrays(driver).await?;
    }

    silence_array(driver).await?;
    report::advance(RESTART_WEIGHT);

    if already_up_to_date {
        log!(
            "Every device already runs the bundle version; confirming it in case a previous run \
             stopped before finishing"
        );
        send_with_retry(
            driver,
            || instruction::ArrayCommitFirmwareUpdate,
            ARRAY_FLASH_TIMEOUT,
            "confirm the installed firmware",
        )
        .await?;
        if !force {
            report::status("Step 1/2: already up to date");
            log!("Step 1/2: every device already runs the bundle version; nothing to do.");
            report::advance(2 + chunks(section));
            return Ok(());
        }
        log!("--force given; updating despite version match.");
    }

    flash_image::<ArrayTarget, L>(driver, &section.binary).await?;

    report::status("Step 1/2: starting the new firmware");
    driver
        .request(instruction::ArrayUpdateFirmware, UPDATE_FIRMWARE_TIMEOUT)
        .await
        .context(
            "Starting the new firmware failed. Every chunk was written, so the devices may have \
             restarted into the new firmware without confirming it; they roll back to the \
             previous firmware on the next restart. Re-run tixel-firmware-updater --force: it \
             confirms the new firmware only when every device reports the bundle version, and \
             otherwise rolls the devices back and writes the firmware again.",
        )?;

    tokio::time::sleep(Duration::from_millis(200)).await;

    let new_versions = send_with_retry(
        driver,
        || instruction::ArrayReadFirmwareVersion,
        SEND_TIMEOUT,
        "read the versions after the update",
    )
    .await?;
    for (idx, versions) in new_versions.iter().enumerate() {
        log!("  device {idx}: after the update = {}", folded(versions));
    }
    if !all_match(new_versions.iter().flatten(), section.version) {
        bail!(
            "Firmware version mismatch after the update; not confirming it. The next restart \
             rolls the devices back to the previous firmware, and a re-run restarts them before \
             writing."
        );
    }

    report::advance(1);
    report::status("Step 1/2: confirming the new firmware");
    send_with_retry(
        driver,
        || instruction::ArrayCommitFirmwareUpdate,
        ARRAY_FLASH_TIMEOUT,
        "confirm the new firmware",
    )
    .await?;
    report::advance(1);
    log!("Step 1/2 complete.");

    Ok(())
}

async fn revert_arrays<L: Transport>(driver: &Controller<L>) -> Result<()> {
    log!(
        "Not every device runs the bundle version; restarting the devices so that an unfinished \
         update rolls back before writing"
    );
    report::status("Step 1/2: restarting the devices");
    for idx in 0..driver.units().len() {
        retry(&format!("restart device {idx}"), || {
            driver.request_to(idx, instruction::GatewayResetArray, ARRAY_FLASH_TIMEOUT)
        })
        .await?;
    }
    tokio::time::sleep(ARRAY_REVERT_WAIT).await;
    send_with_retry(
        driver,
        || instruction::ArrayInit,
        ARRAY_INIT_TIMEOUT,
        "reconnect to the devices after the restart",
    )
    .await?;
    Ok(())
}

async fn silence_array<L: Transport>(driver: &Controller<L>) -> Result<()> {
    report::status("Step 1/2: stopping the output");
    let silent = Bytes::from(vec![0u8; Tixel::NUM_TRANSDUCERS]);
    send_with_retry(
        driver,
        || {
            instruction::ArrayConfigSilencer::fixed_completion_time(
                instruction::SILENCER_DEFAULT_COMPLETION_STEPS_PHASE,
                instruction::SILENCER_DEFAULT_COMPLETION_STEPS_INTENSITY,
            )
        },
        SEND_TIMEOUT,
        "reset the silencer",
    )
    .await?;
    send_with_retry(
        driver,
        || instruction::ArrayConfigPattern {
            bank: PatternBank::B0,
            divider: LEGACY_SAFE_SILENCE_DIVIDER,
            size: 1,
            loop_behavior: LoopBehavior::ONCE,
        },
        SEND_TIMEOUT,
        "prepare a silent pattern",
    )
    .await?;
    send_with_retry(
        driver,
        || instruction::ArrayWritePatternIntensity {
            bank: PatternBank::B0,
            index: 0,
            data: silent.clone(),
        },
        SEND_TIMEOUT,
        "write the silent pattern",
    )
    .await?;
    send_with_retry(
        driver,
        || instruction::ArrayChangePatternBank {
            bank: PatternBank::B0,
            transition_mode: instruction::TRANSITION_MODE_IMMEDIATE,
        },
        SEND_TIMEOUT,
        "switch to the silent pattern",
    )
    .await?;
    tokio::time::sleep(DRIVE_SETTLE_DELAY).await;
    send_with_retry(
        driver,
        || instruction::EnableSync { enabled: false },
        SEND_TIMEOUT,
        "stop synchronization",
    )
    .await?;
    Ok(())
}

trait FlashTarget {
    const STEP: &'static str;
    const FLASH_TIMEOUT: Duration;
    const MAX_RAM_CHUNK: usize;

    type WriteBuf: Instruction;
    type CheckBuf: Instruction;
    type Flash: Instruction;

    fn write_buf(offset: u32, data: Bytes) -> Self::WriteBuf;
    fn check_buf(expected_crc: u32) -> Self::CheckBuf;
    fn flash(offset: u32) -> Self::Flash;
    fn recovery_hint(chunk_idx: usize, total_chunks: usize) -> String;
}

fn recovery_hint(chunk_idx: usize, total_chunks: usize) -> String {
    format!(
        "Writing stopped at chunk {}/{}; {} chunk(s) were written. The new firmware was never \
         started, so the devices still run their previous firmware and nothing needs repairing — \
         re-run tixel-firmware-updater --force to start over from chunk 1.",
        chunk_idx + 1,
        total_chunks,
        chunk_idx
    )
}

struct ArrayTarget;

impl FlashTarget for ArrayTarget {
    const STEP: &'static str = "1/2";
    const FLASH_TIMEOUT: Duration = ARRAY_FLASH_TIMEOUT;
    const MAX_RAM_CHUNK: usize = instruction::ArrayWriteFirmwareBuf::MAX_CHUNK_SIZE;

    type WriteBuf = instruction::ArrayWriteFirmwareBuf;
    type CheckBuf = instruction::ArrayCheckFirmwareBuf;
    type Flash = instruction::ArrayFlashFirmware;

    fn write_buf(offset: u32, data: Bytes) -> Self::WriteBuf {
        instruction::ArrayWriteFirmwareBuf::new(offset, data)
    }

    fn check_buf(expected_crc: u32) -> Self::CheckBuf {
        instruction::ArrayCheckFirmwareBuf::new(expected_crc)
    }

    fn flash(offset: u32) -> Self::Flash {
        instruction::ArrayFlashFirmware::new(offset)
    }

    fn recovery_hint(chunk_idx: usize, total_chunks: usize) -> String {
        format!(
            "{} If it keeps stopping around the same chunk, power the devices down, reseat their \
             internal board connectors, and retry.",
            recovery_hint(chunk_idx, total_chunks)
        )
    }
}

struct GatewayTarget;

impl FlashTarget for GatewayTarget {
    const STEP: &'static str = "2/2";
    const FLASH_TIMEOUT: Duration = GATEWAY_FLASH_TIMEOUT;
    const MAX_RAM_CHUNK: usize = instruction::GatewayWriteFirmwareBuf::MAX_CHUNK_SIZE;

    type WriteBuf = instruction::GatewayWriteFirmwareBuf;
    type CheckBuf = instruction::GatewayCheckFirmwareBuf;
    type Flash = instruction::GatewayFlashFirmware;

    fn write_buf(offset: u32, data: Bytes) -> Self::WriteBuf {
        instruction::GatewayWriteFirmwareBuf::new(offset, data)
    }

    fn check_buf(expected_crc: u32) -> Self::CheckBuf {
        instruction::GatewayCheckFirmwareBuf::new(expected_crc)
    }

    fn flash(offset: u32) -> Self::Flash {
        instruction::GatewayFlashFirmware::new(offset)
    }

    fn recovery_hint(chunk_idx: usize, total_chunks: usize) -> String {
        recovery_hint(chunk_idx, total_chunks)
    }
}

fn padded(binary: &[u8]) -> Vec<u8> {
    let mut padded = binary.to_vec();
    padded.resize(binary.len().next_multiple_of(FIRMWARE_BUF_SIZE), PAD_BYTE);
    padded
}

async fn flash_image<T: FlashTarget, L: Transport>(
    driver: &Controller<L>,
    binary: &[u8],
) -> Result<()> {
    let padded = padded(binary);
    let total_chunks = padded.len() / FIRMWARE_BUF_SIZE;
    report::status(format_args!("Step {}: writing the firmware", T::STEP));
    log!(
        "Step {}: writing {} bytes in {} 4KB chunk(s)",
        T::STEP,
        padded.len(),
        total_chunks
    );
    for (chunk_idx, chunk) in padded.chunks(FIRMWARE_BUF_SIZE).enumerate() {
        let flash_offset = (chunk_idx * FIRMWARE_BUF_SIZE) as u32;
        flash_chunk::<T, L>(driver, chunk_idx, total_chunks, chunk, flash_offset)
            .await
            .with_context(|| T::recovery_hint(chunk_idx, total_chunks))?;
        log!("  Chunk {}/{} written", chunk_idx + 1, total_chunks);
        report::advance(1);
    }
    Ok(())
}

async fn write_chunk_to_ram<T: FlashTarget, L: Transport>(
    driver: &Controller<L>,
    chunk_idx: usize,
    chunk: &[u8],
) -> Result<()> {
    let mut offset: u32 = 0;
    while (offset as usize) < chunk.len() {
        let end = (offset as usize + T::MAX_RAM_CHUNK).min(chunk.len());
        let data = Bytes::copy_from_slice(&chunk[offset as usize..end]);
        send_with_retry(
            driver,
            || T::write_buf(offset, data.clone()),
            SEND_TIMEOUT,
            &format!("send chunk {} from byte {offset}", chunk_idx + 1),
        )
        .await?;
        offset = end as u32;
    }
    Ok(())
}

async fn flash_chunk<T: FlashTarget, L: Transport>(
    driver: &Controller<L>,
    chunk_idx: usize,
    total_chunks: usize,
    chunk: &[u8],
    flash_offset: u32,
) -> Result<()> {
    let expected_crc = CHUNK_CRC32.checksum(chunk);
    let mut last_err: Option<anyhow::Error> = None;
    for pass in 0..=CHUNK_RETRY_COUNT {
        let attempt = async {
            write_chunk_to_ram::<T, L>(driver, chunk_idx, chunk).await?;
            send_with_retry(
                driver,
                || T::check_buf(expected_crc),
                SEND_TIMEOUT,
                &format!("verify chunk {}", chunk_idx + 1),
            )
            .await?;
            send_with_retry(
                driver,
                || T::flash(flash_offset),
                T::FLASH_TIMEOUT,
                &format!("write chunk {}", chunk_idx + 1),
            )
            .await?;
            Ok::<(), anyhow::Error>(())
        }
        .await;
        match attempt {
            Ok(()) => return Ok(()),
            Err(e) => {
                log!(
                    "  [chunk {}/{}] pass {}/{} failed, re-sending the whole chunk: {:#}",
                    chunk_idx + 1,
                    total_chunks,
                    pass + 1,
                    CHUNK_RETRY_COUNT + 1,
                    e
                );
                last_err = Some(e);
                if pass < CHUNK_RETRY_COUNT {
                    tokio::time::sleep(CHUNK_RETRY_DELAY).await;
                }
            }
        }
    }
    Err(last_err.expect("chunk retry loop must have produced an error")).with_context(|| {
        format!(
            "chunk {} failed after {} full re-sends",
            chunk_idx + 1,
            CHUNK_RETRY_COUNT + 1
        )
    })
}

const GATEWAY_RESET_INITIAL_WAIT: Duration = Duration::from_secs(10);
const GATEWAY_REVIVE_POLL_INTERVAL: Duration = Duration::from_secs(1);
const GATEWAY_REVIVE_TOTAL_BUDGET: Duration = Duration::from_secs(60);

async fn update_gateway<L, O, F>(
    driver: Controller<L>,
    open: &O,
    section: &FirmwareSection,
    force: bool,
    only_unit: Option<usize>,
) -> Result<()>
where
    L: Transport,
    O: Fn() -> F,
    F: Future<Output = Result<Controller<L>>>,
{
    let target_version: FirmwareVersion = section.version.into();
    log!("Step 2/2: target version {target_version}");
    report::status("Step 2/2: reading the current versions");

    let current = send_with_retry(
        &driver,
        || instruction::ReadFirmwareVersion,
        SEND_TIMEOUT,
        "read the current versions",
    )
    .await?;
    for (idx, v) in current.iter().enumerate() {
        log!("  device {idx}: now = {v}");
    }
    report::advance(1);

    let driver = if all_match(current.iter(), section.version) {
        log!(
            "Every device already runs the bundle version; confirming it in case a previous run \
             stopped before finishing"
        );
        send_with_retry(
            &driver,
            || instruction::GatewayCommitFirmwareUpdate,
            GATEWAY_FLASH_TIMEOUT,
            "confirm the installed firmware",
        )
        .await?;
        if !force {
            report::status("Step 2/2: already up to date");
            log!("Step 2/2: every device already runs the bundle version; nothing to do.");
            report::advance(u64::MAX);
            return Ok(());
        }
        log!("--force given; updating despite version match.");
        report::advance(RESTART_WEIGHT * driver.units().len() as u64);
        driver
    } else {
        log!(
            "Not every device runs the bundle version; restarting the devices one by one, \
             starting from the last, so that an unfinished update rolls back before writing"
        );
        let mut driver = driver;
        for unit_idx in (0..driver.units().len()).rev() {
            driver = reboot_unit(driver, open, unit_idx, instruction::GatewayReboot).await?;
        }
        driver
    };

    flash_image::<GatewayTarget, L>(&driver, &section.binary).await?;

    let count = driver.units().len();
    match only_unit {
        Some(idx) => {
            log!("Restarting device {idx} into the new firmware");
            update_gateway_one_unit(driver, open, idx, section).await?;
        }
        None => {
            log!("Restarting {count} device(s) into the new firmware, starting from the last");
            let mut driver = driver;
            for idx in (0..count).rev() {
                driver = update_gateway_one_unit(driver, open, idx, section).await?;
            }
        }
    }

    log!("Step 2/2 complete.");
    log!("Note: the devices restarted; open a new Controller before sending them commands again.");

    Ok(())
}

async fn update_gateway_one_unit<L, O, F>(
    driver: Controller<L>,
    open: &O,
    idx: usize,
    section: &FirmwareSection,
) -> Result<Controller<L>>
where
    L: Transport,
    O: Fn() -> F,
    F: Future<Output = Result<Controller<L>>>,
{
    let driver = reboot_unit(driver, open, idx, instruction::GatewayUpdateFirmware).await?;
    let new_version = retry(&format!("read the version of device {idx}"), || {
        driver.request_to(idx, instruction::ReadFirmwareVersion, SEND_TIMEOUT)
    })
    .await?;
    log!("  [device {idx}] after the update = {new_version}");
    if !triple_eq(new_version, section.version) {
        bail!(
            "Firmware version mismatch on device {idx} after the update; not confirming it. The \
             next restart rolls it back to the previous firmware, and a re-run restarts it before \
             writing."
        );
    }

    log!("  [device {idx}] confirming the new firmware");
    retry(&format!("confirm the new firmware on device {idx}"), || {
        driver.request_to(
            idx,
            instruction::GatewayCommitFirmwareUpdate,
            GATEWAY_FLASH_TIMEOUT,
        )
    })
    .await?;
    Ok(driver)
}

async fn reboot_unit<L, O, F, I>(
    driver: Controller<L>,
    open: &O,
    idx: usize,
    reboot: I,
) -> Result<Controller<L>>
where
    L: Transport,
    O: Fn() -> F,
    F: Future<Output = Result<Controller<L>>>,
    I: Instruction,
{
    report::status(format_args!("Step 2/2: restarting device {idx}"));
    driver
        .request_to(idx, reboot, UPDATE_FIRMWARE_TIMEOUT)
        .await
        .with_context(|| format!("restarting device {idx} failed"))?;
    drop(driver);

    tokio::time::sleep(GATEWAY_RESET_INITIAL_WAIT).await;

    log!("  [device {idx}] waiting for it to come back");
    let driver = reconnect(open, idx).await?;
    report::advance(RESTART_WEIGHT);
    Ok(driver)
}

async fn reconnect<L, O, F>(open: &O, idx: usize) -> Result<Controller<L>>
where
    L: Transport,
    O: Fn() -> F,
    F: Future<Output = Result<Controller<L>>>,
{
    let deadline = std::time::Instant::now() + GATEWAY_REVIVE_TOTAL_BUDGET;
    let mut attempt = 0usize;
    loop {
        attempt += 1;
        match open().await {
            Ok(driver) => return Ok(driver),
            Err(e) => {
                if std::time::Instant::now() >= deadline {
                    return Err(e.context(format!(
                        "device {idx} did not come back within {} s after the restart",
                        GATEWAY_REVIVE_TOTAL_BUDGET.as_secs()
                    )));
                }
                log!(
                    "  [device {}] attempt {}: not back yet ({:#}); retrying in {} ms",
                    idx,
                    attempt,
                    e,
                    GATEWAY_REVIVE_POLL_INTERVAL.as_millis()
                );
                tokio::time::sleep(GATEWAY_REVIVE_POLL_INTERVAL).await;
            }
        }
    }
}

fn triple_eq(v: FirmwareVersion, t: VersionTriple) -> bool {
    v.major == t.major && v.minor == t.minor && v.patch == t.patch
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;
    use std::net::SocketAddrV6;
    use std::sync::{Arc, Mutex};

    use tixel_rs_core::protocol::{Tag, TixelHeader};
    use tixel_rs_firmware_emulator::{EMULATOR_FIRMWARE_VERSION, EmulatorTransport, unit_addr};

    use super::*;

    const UNITS: usize = 2;

    type Sent = Arc<Mutex<Vec<(Option<usize>, Tag, Vec<u8>)>>>;

    #[derive(Clone)]
    struct Recorder {
        inner: EmulatorTransport,
        sent: Sent,
    }

    impl Transport for Recorder {
        type Instant = u64;
        type Error = Infallible;

        fn now(&self) -> u64 {
            self.inner.now()
        }

        fn signed_nanos_between(earlier: u64, later: u64) -> i128 {
            EmulatorTransport::signed_nanos_between(earlier, later)
        }

        fn after(instant: u64, duration: Duration) -> u64 {
            EmulatorTransport::after(instant, duration)
        }

        fn sleep_until(&self, deadline: u64) -> impl Future<Output = ()> {
            self.inner.sleep_until(deadline)
        }

        fn all_devices_dst(&self) -> SocketAddrV6 {
            self.inner.all_devices_dst()
        }

        fn send_to(
            &self,
            dst: SocketAddrV6,
            datagram: &[u8],
        ) -> impl Future<Output = Result<(), Infallible>> {
            let unit = (0..UNITS).find(|&unit| unit_addr(unit) == *dst.ip());
            let tag = Tag::from(datagram[std::mem::offset_of!(TixelHeader, tag)]);
            let payload = datagram[size_of::<TixelHeader>()..].to_vec();
            self.sent.lock().unwrap().push((unit, tag, payload));
            self.inner.send_to(dst, datagram)
        }

        fn try_recv_from(
            &self,
            buf: &mut [u8],
        ) -> Result<Option<(usize, SocketAddrV6, u64)>, Infallible> {
            self.inner.try_recv_from(buf)
        }

        fn readable(&self) -> impl Future<Output = Result<(), Infallible>> {
            self.inner.readable()
        }
    }

    fn section(version: VersionTriple) -> Option<FirmwareSection> {
        Some(FirmwareSection {
            version,
            binary: vec![0x5A; FIRMWARE_BUF_SIZE + 1],
        })
    }

    fn running() -> VersionTriple {
        EMULATOR_FIRMWARE_VERSION.into()
    }

    fn other() -> VersionTriple {
        let v = running();
        VersionTriple::new(v.major, v.minor, v.patch.wrapping_add(1))
    }

    async fn run_on_emulator(bundle: FirmwareBundle, force: bool) -> (Result<()>, Vec<String>) {
        let recorder = Recorder {
            inner: EmulatorTransport::new(UNITS),
            sent: Sent::default(),
        };
        let geometry = Geometry::new(vec![Tixel::default(); UNITS]);
        let option = TransportOption {
            init_on_open: false,
            ..Default::default()
        };
        let open = || async {
            Controller::open_with(&geometry, recorder.clone(), &option)
                .await
                .context("open")
        };
        let result = run(open, &bundle, force, None).await;
        let steps = recorder
            .sent
            .lock()
            .unwrap()
            .iter()
            .filter_map(|(unit, tag, payload)| {
                let target = unit.map_or("*".to_string(), |unit| unit.to_string());
                match tag {
                    Tag::ArrayFlashFirmware | Tag::GatewayFlashFirmware => {
                        let offset = u32::from_le_bytes(payload[..4].try_into().unwrap());
                        Some(format!("{tag:?}@{offset:#x}"))
                    }
                    Tag::ArrayUpdateFirmware
                    | Tag::ArrayCommitFirmwareUpdate
                    | Tag::GatewayUpdateFirmware
                    | Tag::GatewayCommitFirmwareUpdate
                    | Tag::GatewayResetArray
                    | Tag::GatewayReboot => Some(format!("{tag:?}->{target}")),
                    _ => None,
                }
            })
            .collect();
        (result, steps)
    }

    #[tokio::test(start_paused = true)]
    async fn a_matching_bundle_is_committed_first_and_then_reflashed_in_order_when_forced() {
        let bundle = FirmwareBundle {
            built_at: String::new(),
            array: section(running()),
            gateway: section(running()),
        };

        let (result, steps) = run_on_emulator(bundle, true).await;

        result.unwrap();
        assert_eq!(
            steps,
            [
                "ArrayCommitFirmwareUpdate->*",
                "ArrayFlashFirmware@0x0",
                "ArrayFlashFirmware@0x1000",
                "ArrayUpdateFirmware->*",
                "ArrayCommitFirmwareUpdate->*",
                "GatewayCommitFirmwareUpdate->*",
                "GatewayFlashFirmware@0x0",
                "GatewayFlashFirmware@0x1000",
                "GatewayUpdateFirmware->1",
                "GatewayCommitFirmwareUpdate->1",
                "GatewayUpdateFirmware->0",
                "GatewayCommitFirmwareUpdate->0",
            ]
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_matching_bundle_is_only_committed_without_force() {
        let bundle = FirmwareBundle {
            built_at: String::new(),
            array: section(running()),
            gateway: section(running()),
        };

        let (result, steps) = run_on_emulator(bundle, false).await;

        result.unwrap();
        assert_eq!(
            steps,
            [
                "ArrayCommitFirmwareUpdate->*",
                "GatewayCommitFirmwareUpdate->*"
            ]
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_mismatched_array_is_reset_before_flashing_and_never_committed() {
        let bundle = FirmwareBundle {
            built_at: String::new(),
            array: section(other()),
            gateway: None,
        };

        let (result, steps) = run_on_emulator(bundle, true).await;

        assert!(
            format!("{:#}", result.unwrap_err()).contains("not confirming"),
            "the emulator keeps reporting its own version"
        );
        assert_eq!(
            steps,
            [
                "GatewayResetArray->0",
                "GatewayResetArray->1",
                "ArrayFlashFirmware@0x0",
                "ArrayFlashFirmware@0x1000",
                "ArrayUpdateFirmware->*",
            ]
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_mismatched_gateway_is_rebooted_downstream_first_and_never_committed() {
        let bundle = FirmwareBundle {
            built_at: String::new(),
            array: None,
            gateway: section(other()),
        };

        let (result, steps) = run_on_emulator(bundle, false).await;

        assert!(format!("{:#}", result.unwrap_err()).contains("not confirming"));
        assert_eq!(
            steps,
            [
                "GatewayReboot->1",
                "GatewayReboot->0",
                "GatewayFlashFirmware@0x0",
                "GatewayFlashFirmware@0x1000",
                "GatewayUpdateFirmware->1",
            ]
        );
    }

    #[test]
    fn a_device_reports_one_version_or_mixed() {
        let a = EMULATOR_FIRMWARE_VERSION;
        let b = FirmwareVersion::from(other());
        assert_eq!(folded(&[a, a, a]), a.to_string());
        assert_eq!(folded(&[a, b, a]), "mixed");
    }

    #[test]
    fn a_bundle_has_one_version_or_is_rejected() {
        let mut bundle = FirmwareBundle {
            built_at: String::new(),
            array: section(running()),
            gateway: section(running()),
        };
        assert_eq!(bundle_version(&bundle).unwrap(), EMULATOR_FIRMWARE_VERSION);
        bundle.gateway = section(other());
        assert!(bundle_version(&bundle).is_err());
        bundle.array = None;
        assert_eq!(
            bundle_version(&bundle).unwrap(),
            FirmwareVersion::from(other())
        );
    }

    #[test]
    fn an_image_is_padded_to_whole_chunks_with_erased_bytes() {
        assert_eq!(padded(&[1; FIRMWARE_BUF_SIZE]).len(), FIRMWARE_BUF_SIZE);
        let image = padded(&[1; FIRMWARE_BUF_SIZE + 1]);
        assert_eq!(image.len(), 2 * FIRMWARE_BUF_SIZE);
        assert!(
            image[FIRMWARE_BUF_SIZE + 1..]
                .iter()
                .all(|&b| b == PAD_BYTE)
        );
    }
}
