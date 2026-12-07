use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use bytes::Bytes;
use clap::Parser;
use crc::{CRC_32_ISCSI, Crc};
use tixel_firmware_bundle::{FirmwareBundle, FirmwareSection, VersionTriple};
use tixel_rs::instruction::Instruction;
use tixel_rs::value::{LoopBehavior, PatternBank};
use tixel_rs::{Controller, Geometry, geometry::Tixel, instruction};
use tixel_rs::{Interface, TransportOption};
use tixel_rs_core::protocol::FirmwareVersion;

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

fn retry_delay(attempt: usize) -> Duration {
    (RETRY_DELAY_BASE * 2u32.saturating_pow(attempt as u32)).min(RETRY_DELAY_MAX)
}

async fn send_with_retry<I>(
    driver: &Controller,
    make_instruction: impl Fn() -> I,
    timeout: Duration,
    label: &str,
) -> Result<Vec<<<I as Instruction>::Response as tixel_rs::instruction::Response>::Output>>
where
    I: Instruction,
{
    let mut last_err: Option<tixel_rs::Error> = None;
    for attempt in 0..=RETRY_COUNT {
        match driver.request(make_instruction(), timeout).await {
            Ok(out) => return Ok(out),
            Err(e) => {
                eprintln!(
                    "  [{label}] attempt {}/{} failed: {}",
                    attempt + 1,
                    RETRY_COUNT + 1,
                    e
                );
                last_err = Some(e);
                if attempt < RETRY_COUNT {
                    tokio::time::sleep(retry_delay(attempt)).await;
                }
            }
        }
    }
    Err(anyhow!(
        "{label} failed after {} attempts: {}",
        RETRY_COUNT + 1,
        last_err.expect("retry loop must have produced an error")
    ))
}

#[derive(Parser)]
#[command(name = "tixel-firmware-updater", about = "Tixel firmware updater")]
struct Cli {
    /// Path to the firmware bundle file (.txlfw)
    bundle: PathBuf,

    /// Network interface name (e.g. enp7s0). Autodetected when omitted.
    #[arg(long)]
    interface: Option<String>,

    /// Number of Tixel Units expected on the chain.
    #[arg(long, default_value_t = 1)]
    units: usize,

    /// Force update even if version already matches.
    #[arg(long, default_value_t = false)]
    force: bool,

    /// Reset only this Gateway unit index into the new firmware. Every unit is still staged,
    /// but the remaining ones keep running their current firmware.
    #[arg(long)]
    unit: Option<usize>,

    /// Only print the bundle versions and the versions every Unit runs now; flash nothing.
    #[arg(long, conflicts_with_all = ["force", "unit"])]
    check: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Cli::parse();
    let bundle =
        FirmwareBundle::read(std::fs::File::open(&args.bundle).with_context(|| {
            format!("failed to open firmware bundle: {}", args.bundle.display())
        })?)
        .with_context(|| format!("failed to parse firmware bundle: {}", args.bundle.display()))?;

    println!("Loaded bundle: built_at=\"{}\"", bundle.built_at);

    let option = TransportOption {
        iface: Interface::from(args.interface.as_deref()),
        init_arrays_on_open: false,
        ..Default::default()
    };
    let geometry = Geometry::new(vec![Tixel::default(); args.units]);
    let driver = Controller::open(&geometry, &option)
        .await
        .context("failed to open UDP link")?;

    if args.check {
        return check(&driver, &bundle).await;
    }

    if let Some(section) = &bundle.array {
        update_array(&driver, section, args.force).await?;
    } else {
        println!("Bundle does not contain an Array section, skipping Array update.");
    }

    if let Some(section) = &bundle.gateway {
        update_gateway(&driver, section, args.force, args.unit).await?;
    } else {
        println!("Bundle does not contain a Gateway section, skipping Gateway update.");
    }

    Ok(())
}

async fn check(driver: &Controller, bundle: &FirmwareBundle) -> Result<()> {
    if let Some(section) = &bundle.gateway {
        println!(
            "bundle Gateway = {}",
            FirmwareVersion::from(section.version)
        );
        let current = send_with_retry(
            driver,
            || instruction::ReadFirmwareVersion,
            SEND_TIMEOUT,
            "ReadFirmwareVersion",
        )
        .await?;
        for (unit_idx, v) in current.iter().enumerate() {
            println!("unit {unit_idx}: Gateway now = {v}");
        }
    }
    if let Some(section) = &bundle.array {
        println!("bundle Array = {}", FirmwareVersion::from(section.version));
        send_with_retry(
            driver,
            || instruction::ArrayInit,
            ARRAY_INIT_TIMEOUT,
            "ArrayInit",
        )
        .await?;
        let current = send_with_retry(
            driver,
            || instruction::ArrayReadFirmwareVersion,
            SEND_TIMEOUT,
            "ArrayReadFirmwareVersion",
        )
        .await?;
        for (unit_idx, versions) in current.iter().enumerate() {
            for (dev_idx, v) in versions.iter().enumerate() {
                println!("unit {unit_idx} dev {dev_idx}: Array now = {v}");
            }
        }
    }
    Ok(())
}

async fn update_array(driver: &Controller, section: &FirmwareSection, force: bool) -> Result<()> {
    let target_version: FirmwareVersion = section.version.into();
    println!(
        "Target Array firmware version: {}.{}.{}",
        target_version.major, target_version.minor, target_version.patch
    );

    println!("Initializing Array Module (host-driven enumerate)");
    send_with_retry(
        driver,
        || instruction::ArrayInit,
        ARRAY_INIT_TIMEOUT,
        "ArrayInit",
    )
    .await?;

    silence_array(driver).await?;

    println!("Committing any pending firmware update (recovery from prior interrupted run)");
    send_with_retry(
        driver,
        || instruction::ArrayCommitFirmwareUpdate,
        ARRAY_FLASH_TIMEOUT,
        "ArrayCommitFirmwareUpdate (pre-update recovery)",
    )
    .await?;

    let current = send_with_retry(
        driver,
        || instruction::ArrayReadFirmwareVersion,
        SEND_TIMEOUT,
        "ArrayReadFirmwareVersion (pre-update)",
    )
    .await?;
    for (unit_idx, versions) in current.iter().enumerate() {
        for (dev_idx, v) in versions.iter().enumerate() {
            println!(
                "  Unit {} dev {}: current Array version = {}",
                unit_idx, dev_idx, v
            );
        }
    }

    let already_up_to_date = current
        .iter()
        .all(|versions| versions.iter().all(|v| triple_eq(*v, section.version)));
    if already_up_to_date && !force {
        println!("All Array Modules already match the bundle version; nothing to do.");
        return Ok(());
    }
    if already_up_to_date && force {
        println!("--force given; updating despite version match.");
    }

    let mut padded = section.binary.clone();
    let pad = (FIRMWARE_BUF_SIZE - (padded.len() % FIRMWARE_BUF_SIZE)) % FIRMWARE_BUF_SIZE;
    if pad > 0 {
        padded.extend(std::iter::repeat_n(PAD_BYTE, pad));
    }
    assert!(padded.len().is_multiple_of(FIRMWARE_BUF_SIZE));

    let total_chunks = padded.len() / FIRMWARE_BUF_SIZE;
    println!(
        "Flashing {} bytes in {} 4KB chunk(s)",
        padded.len(),
        total_chunks
    );

    for (chunk_idx, chunk) in padded.chunks(FIRMWARE_BUF_SIZE).enumerate() {
        let flash_offset = (chunk_idx * FIRMWARE_BUF_SIZE) as u32;
        flash_chunk::<ArrayTarget>(driver, chunk_idx, total_chunks, chunk, flash_offset)
            .await
            .with_context(|| array_flash_recovery_hint(chunk_idx, total_chunks, flash_offset))?;
        println!(
            "  Chunk {}/{} flashed at offset {:#08x}",
            chunk_idx + 1,
            total_chunks,
            flash_offset
        );
    }

    println!(
        "Marking firmware as updated and triggering lane reset (waits up to ~5s for re-enumeration)"
    );
    driver
        .request(instruction::ArrayUpdateFirmware, UPDATE_FIRMWARE_TIMEOUT)
        .await
        .context(
            "ArrayUpdateFirmware failed. Every chunk was staged, so the Array Modules may have \
             rebooted into the new firmware without being marked booted; they revert to the old \
             firmware on the next reset. Re-run tixel-firmware-updater --force: it commits the pending \
             update first and then re-flashes if needed.",
        )?;

    tokio::time::sleep(Duration::from_millis(200)).await;

    let new_versions = send_with_retry(
        driver,
        || instruction::ArrayReadFirmwareVersion,
        SEND_TIMEOUT,
        "ArrayReadFirmwareVersion (post-update)",
    )
    .await?;
    for (unit_idx, versions) in new_versions.iter().enumerate() {
        for (dev_idx, v) in versions.iter().enumerate() {
            println!(
                "  Unit {} dev {}: post-update Array version = {}",
                unit_idx, dev_idx, v
            );
        }
    }
    if !new_versions
        .iter()
        .all(|versions| versions.iter().all(|v| triple_eq(*v, section.version)))
    {
        bail!("Firmware version mismatch after update; refusing to commit.");
    }

    println!("Committing new firmware (mark_booted)");
    send_with_retry(
        driver,
        || instruction::ArrayCommitFirmwareUpdate,
        ARRAY_FLASH_TIMEOUT,
        "ArrayCommitFirmwareUpdate",
    )
    .await?;
    println!("Array firmware update complete.");

    Ok(())
}

async fn silence_array(driver: &Controller) -> Result<()> {
    println!("Silencing emission and stopping sync_u before flashing");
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
        "ArrayConfigSilencer (drop strict mode)",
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
        "ArrayConfigPattern (silence)",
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
        "ArrayWritePatternIntensity (silence)",
    )
    .await?;
    send_with_retry(
        driver,
        || instruction::ArrayChangePatternBank {
            bank: PatternBank::B0,
            transition_mode: instruction::TRANSITION_MODE_IMMEDIATE,
        },
        SEND_TIMEOUT,
        "ArrayChangePatternBank (silence)",
    )
    .await?;
    tokio::time::sleep(DRIVE_SETTLE_DELAY).await;
    send_with_retry(
        driver,
        || instruction::EnableSync { enabled: false },
        SEND_TIMEOUT,
        "EnableSync(false)",
    )
    .await?;
    Ok(())
}

/// The three instructions that stage one firmware chunk. Array and gateway differ only in
/// which of them they name, so the retry loop below is written once.
trait FlashTarget {
    const NAME: &'static str;
    const FLASH_TIMEOUT: Duration;
    const MAX_RAM_CHUNK: usize;

    type WriteBuf: Instruction;
    type CheckBuf: Instruction;
    type Flash: Instruction;

    fn write_buf(offset: u32, data: Bytes) -> Self::WriteBuf;
    fn check_buf(expected_crc: u32) -> Self::CheckBuf;
    fn flash(offset: u32) -> Self::Flash;
}

struct ArrayTarget;

impl FlashTarget for ArrayTarget {
    const NAME: &'static str = "Array";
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
}

struct GatewayTarget;

impl FlashTarget for GatewayTarget {
    const NAME: &'static str = "Gateway";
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
}

async fn write_chunk_to_ram<T: FlashTarget>(driver: &Controller, chunk: &[u8]) -> Result<()> {
    let mut offset: u32 = 0;
    while (offset as usize) < chunk.len() {
        let end = (offset as usize + T::MAX_RAM_CHUNK).min(chunk.len());
        let data = Bytes::copy_from_slice(&chunk[offset as usize..end]);
        send_with_retry(
            driver,
            || T::write_buf(offset, data.clone()),
            SEND_TIMEOUT,
            &format!("{}WriteFirmwareBuf @ offset={offset:#x}", T::NAME),
        )
        .await?;
        offset = end as u32;
    }
    Ok(())
}

async fn flash_chunk<T: FlashTarget>(
    driver: &Controller,
    chunk_idx: usize,
    total_chunks: usize,
    chunk: &[u8],
    flash_offset: u32,
) -> Result<()> {
    let expected_crc = CHUNK_CRC32.checksum(chunk);
    let mut last_err: Option<anyhow::Error> = None;
    for pass in 0..=CHUNK_RETRY_COUNT {
        let attempt = async {
            write_chunk_to_ram::<T>(driver, chunk).await?;
            send_with_retry(
                driver,
                || T::check_buf(expected_crc),
                SEND_TIMEOUT,
                &format!("{}CheckFirmwareBuf chunk {}", T::NAME, chunk_idx + 1),
            )
            .await?;
            send_with_retry(
                driver,
                || T::flash(flash_offset),
                T::FLASH_TIMEOUT,
                &format!("{}FlashFirmware chunk {}", T::NAME, chunk_idx + 1),
            )
            .await?;
            Ok::<(), anyhow::Error>(())
        }
        .await;
        match attempt {
            Ok(()) => return Ok(()),
            Err(e) => {
                eprintln!(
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

fn array_flash_recovery_hint(chunk_idx: usize, total_chunks: usize, flash_offset: u32) -> String {
    format!(
        "Array flashing stopped at chunk {}/{} (DFU offset {flash_offset:#08x}); {} chunk(s) were \
         staged. ArrayUpdateFirmware was never sent, so the Array Modules still run the old \
         firmware and no recovery flash is required — just re-run tixel-firmware-updater --force to \
         restart from chunk 1. If it keeps stopping around the same chunk, this is errata 5 \
         (UART daisy-chain stalls while driving, see specs/hardware-design.md): power the Units \
         down, reseat the half-bridge board connectors, and retry.",
        chunk_idx + 1,
        total_chunks,
        chunk_idx
    )
}

const GATEWAY_RESET_INITIAL_WAIT: Duration = Duration::from_secs(10);
const GATEWAY_REVIVE_POLL_INTERVAL: Duration = Duration::from_secs(1);
const GATEWAY_REVIVE_TOTAL_BUDGET: Duration = Duration::from_secs(60);

async fn update_gateway(
    driver: &Controller,
    section: &FirmwareSection,
    force: bool,
    only_unit: Option<usize>,
) -> Result<()> {
    let target_version: FirmwareVersion = section.version.into();
    println!(
        "Target Gateway firmware version: {}.{}.{}",
        target_version.major, target_version.minor, target_version.patch
    );

    println!(
        "Committing any pending Gateway firmware update (recovery from prior interrupted run)"
    );
    let _ = driver
        .request(instruction::GatewayCommitFirmwareUpdate, SEND_TIMEOUT)
        .await;

    let current = send_with_retry(
        driver,
        || instruction::ReadFirmwareVersion,
        SEND_TIMEOUT,
        "ReadFirmwareVersion (Gateway pre-update)",
    )
    .await?;
    for (idx, v) in current.iter().enumerate() {
        println!(
            "  Unit {}: current Gateway version = {}.{}.{}",
            idx, v.major, v.minor, v.patch
        );
    }

    let already_up_to_date = current.iter().all(|v| triple_eq(*v, section.version));
    if already_up_to_date && !force {
        println!("All Gateways already match the bundle version; nothing to do.");
        return Ok(());
    }
    if already_up_to_date && force {
        println!("--force given; updating despite version match.");
    }

    let mut padded = section.binary.clone();
    let pad = (FIRMWARE_BUF_SIZE - (padded.len() % FIRMWARE_BUF_SIZE)) % FIRMWARE_BUF_SIZE;
    if pad > 0 {
        padded.extend(std::iter::repeat_n(PAD_BYTE, pad));
    }
    assert!(padded.len().is_multiple_of(FIRMWARE_BUF_SIZE));

    let total_chunks = padded.len() / FIRMWARE_BUF_SIZE;
    println!(
        "Flashing Gateway: {} bytes in {} 4KB chunk(s) (broadcast — all Units in parallel)",
        padded.len(),
        total_chunks
    );

    for (chunk_idx, chunk) in padded.chunks(FIRMWARE_BUF_SIZE).enumerate() {
        let flash_offset = (chunk_idx * FIRMWARE_BUF_SIZE) as u32;
        flash_chunk::<GatewayTarget>(driver, chunk_idx, total_chunks, chunk, flash_offset)
            .await
            .with_context(|| {
                format!(
                    "Gateway flashing stopped at chunk {}/{} (DFU offset {flash_offset:#08x}); \
                     {} chunk(s) were staged. GatewayUpdateFirmware was never sent, so every \
                     Gateway still runs the old firmware — re-run tixel-firmware-updater --force to \
                     restart from chunk 1.",
                    chunk_idx + 1,
                    total_chunks,
                    chunk_idx
                )
            })?;
        println!(
            "  Chunk {}/{} flashed at offset {:#08x}",
            chunk_idx + 1,
            total_chunks,
            flash_offset
        );
    }

    let unit_count = driver.units().len();
    match only_unit {
        Some(unit_idx) => {
            if unit_idx >= unit_count {
                bail!("--unit {unit_idx} is out of range for a chain of {unit_count} unit(s)");
            }
            println!("Reset phase: unit {unit_idx} only");
            update_gateway_one_unit(driver, unit_idx, section).await?;
        }
        None => {
            println!("Reset phase: unicast downstream-first across {unit_count} unit(s)");
            for unit_idx in (0..unit_count).rev() {
                update_gateway_one_unit(driver, unit_idx, section).await?;
            }
        }
    }

    println!("Gateway firmware update complete.");
    println!(
        "Note: every Gateway lost its enumeration state on reboot; the host application will \
         need to re-initialize (Controller::open) before issuing Array commands."
    );

    Ok(())
}

async fn update_gateway_one_unit(
    driver: &Controller,
    unit_idx: usize,
    section: &FirmwareSection,
) -> Result<()> {
    println!("  [unit {unit_idx}] sending GatewayUpdateFirmware (sys_reset will follow)");
    driver
        .request_to(
            unit_idx,
            instruction::GatewayUpdateFirmware,
            UPDATE_FIRMWARE_TIMEOUT,
        )
        .await
        .with_context(|| format!("GatewayUpdateFirmware (unit {unit_idx}) failed"))?;

    tokio::time::sleep(GATEWAY_RESET_INITIAL_WAIT).await;

    println!("  [unit {unit_idx}] polling for revival via ReadFirmwareVersion");
    let new_version = poll_unit_alive(driver, unit_idx).await?;
    println!(
        "  [unit {unit_idx}] post-update Gateway version = {}.{}.{}",
        new_version.major, new_version.minor, new_version.patch
    );
    if !triple_eq(new_version, section.version) {
        bail!("Gateway firmware version mismatch on unit {unit_idx}; refusing to commit.");
    }

    println!("  [unit {unit_idx}] committing new firmware (mark_booted)");
    send_to_with_retry(
        driver,
        unit_idx,
        || instruction::GatewayCommitFirmwareUpdate,
        GATEWAY_FLASH_TIMEOUT,
        &format!("GatewayCommitFirmwareUpdate (unit {unit_idx})"),
    )
    .await?;
    Ok(())
}

async fn send_to_with_retry<I>(
    driver: &Controller,
    unit_idx: usize,
    make_instruction: impl Fn() -> I,
    timeout: Duration,
    label: &str,
) -> Result<<<I as Instruction>::Response as tixel_rs::instruction::Response>::Output>
where
    I: Instruction,
{
    let mut last_err: Option<tixel_rs::Error> = None;
    for attempt in 0..=RETRY_COUNT {
        match driver
            .request_to(unit_idx, make_instruction(), timeout)
            .await
        {
            Ok(out) => return Ok(out),
            Err(e) => {
                eprintln!(
                    "  [{label}] attempt {}/{} failed: {}",
                    attempt + 1,
                    RETRY_COUNT + 1,
                    e
                );
                last_err = Some(e);
                if attempt < RETRY_COUNT {
                    tokio::time::sleep(retry_delay(attempt)).await;
                }
            }
        }
    }
    Err(anyhow!(
        "{label} failed after {} attempts: {}",
        RETRY_COUNT + 1,
        last_err.expect("retry loop must have produced an error")
    ))
}

async fn poll_unit_alive(driver: &Controller, unit_idx: usize) -> Result<FirmwareVersion> {
    let deadline = std::time::Instant::now() + GATEWAY_REVIVE_TOTAL_BUDGET;
    let mut attempt = 0usize;
    loop {
        attempt += 1;
        match driver
            .request_to(unit_idx, instruction::ReadFirmwareVersion, SEND_TIMEOUT)
            .await
        {
            Ok(v) => return Ok(v),
            Err(e) => {
                if std::time::Instant::now() >= deadline {
                    return Err(anyhow!(
                        "Gateway unit {} did not respond within {} s after reset (last error: {})",
                        unit_idx,
                        GATEWAY_REVIVE_TOTAL_BUDGET.as_secs(),
                        e
                    ));
                }
                eprintln!(
                    "  [poll unit {}] attempt {} failed (still down?): {}; retrying in {} ms",
                    unit_idx,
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
