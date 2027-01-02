use std::{num::NonZeroUsize, time::Duration};

use anyhow::Context;
use crc::Crc;
use tixel_firmware_bundle::FirmwareSection;
use tixel_firmware_protocol::{
    array::{
        ArrayInstruction, FIRMWARE_BUF_SIZE, NUM_BLOCKS_PER_LANE,
        instruction::{
            CheckFirmwareBuf, CommitFirmwareUpdate, ConfigId, FlashFirmware, ReadFirmwareVersion,
            SyncTerminal, UpdateFirmware, WriteFirmwareBuf,
        },
    },
    gateway::instruction::GatewayResetArray,
    params::CRC32_ALGORITHM,
};
use tixel_rs::{
    FirmwareVersion, Interface,
    controller::Controller,
    geometry::{Geometry, Tixel},
};

use crate::{
    SEND_TIMEOUT,
    open::open,
    report::{self, log},
    retry::{request, retry},
};

const CHUNK_CRC32: Crc<u32> = Crc::<u32>::new(&CRC32_ALGORITHM);
const CHUNK_RETRY_COUNT: usize = 3;
const CHUNK_RETRY_DELAY: Duration = Duration::from_secs(1);
const PAD_BYTE: u8 = 0xFF;

const ARRAY_FLASH_TIMEOUT: Duration = Duration::from_secs(5);
const ARRAY_RESET_TIMEOUT: Duration = Duration::from_secs(5);
const ARRAY_RESET_INITIAL_WAIT: Duration = Duration::from_secs(30);
const ARRAY_REVIVE_POLL_INTERVAL: Duration = Duration::from_secs(5);
const ARRAY_REVIVE_TOTAL_BUDGET: Duration = Duration::from_secs(60);

pub async fn update_array(
    iface: &Interface,
    devices: NonZeroUsize,
    target_version: FirmwareVersion,
    firmware: &FirmwareSection,
    force: bool,
) -> anyhow::Result<()> {
    log!("Step 1/2: target version {target_version}");

    if firmware.binary.is_empty() || firmware.binary.len() > 512 * 1024 {
        anyhow::bail!("Firmware size is invalid: {}", firmware.binary.len());
    }

    let geometry = Geometry::new(vec![Tixel::default(); devices.get()]);
    let (_, controller) = open(&geometry, iface).await?;

    log!("Step 1/2: reading the current versions");

    if let Err(e) = retry("connect to the devices", || assign_ids(&controller)).await {
        log!("  {e:#}; restarting the devices");
        restart(&controller).await?;
    }

    let current = read_versions(&controller, "now").await?;

    if current.iter().flatten().all(|&v| v == target_version) {
        log!(
            "Every device already runs the bundle version; confirming it in case a previous run stopped before finishing"
        );
        send_with_retry(
            &controller,
            CommitFirmwareUpdate,
            ARRAY_FLASH_TIMEOUT,
            "confirm the installed firmware",
        )
        .await?;
        if !force {
            log!("Step 1/2: every device already runs the bundle version; nothing to do.");
            return Ok(());
        }
        log!("--force given; updating despite version match.");
    } else {
        log!(
            "Not every device runs the bundle version; restarting the devices, so that an unfinished update rolls back before writing"
        );
        restart(&controller).await?;
    }

    let mut image = firmware.binary.clone();
    image.resize(image.len().next_multiple_of(FIRMWARE_BUF_SIZE), PAD_BYTE);
    let total_chunks = image.len() / FIRMWARE_BUF_SIZE;
    log!(
        "Step 1/2: writing {} bytes in {total_chunks} 4KB chunk(s)",
        image.len()
    );
    let bar = report::progress(total_chunks);
    for (chunk_idx, chunk) in image.chunks(FIRMWARE_BUF_SIZE).enumerate() {
        flash_chunk(&controller, chunk_idx, total_chunks, chunk)
            .await
            .with_context(|| format!("Writing stopped at chunk {}/{total_chunks}; {chunk_idx} chunk(s) were written. Re-run tixel-firmware-updater --force to start over from chunk 1.", chunk_idx + 1))?;
        log!("  Chunk {}/{total_chunks} written", chunk_idx + 1);
        bar.inc(1);
    }

    log!("Restarting {devices} device(s) into the new firmware");
    send_with_retry(
        &controller,
        UpdateFirmware,
        ARRAY_FLASH_TIMEOUT,
        "select the new firmware",
    )
    .await?;
    restart(&controller).await?;

    let updated = read_versions(&controller, "after the update").await?;
    if !updated.iter().flatten().all(|&v| v == target_version) {
        anyhow::bail!(
            "Firmware version mismatch after the update; not confirming it. The next restart rolls it back to the previous firmware, and a re-run restarts it before writing."
        );
    }
    if force {
        log!("  --force specified; cannot verify if the firmware was actually updated");
    }

    log!("  confirming the new firmware");
    send_with_retry(
        &controller,
        CommitFirmwareUpdate,
        ARRAY_FLASH_TIMEOUT,
        "confirm the new firmware on devices",
    )
    .await?;

    log!("Step 1/2 complete.");

    Ok(())
}

async fn flash_chunk(
    controller: &Controller,
    chunk_idx: usize,
    total_chunks: usize,
    chunk: &[u8],
) -> anyhow::Result<()> {
    let number = chunk_idx + 1;
    let expected_crc = CHUNK_CRC32.checksum(chunk);
    let flash_offset = (chunk_idx * FIRMWARE_BUF_SIZE) as u32;
    let mut pass = 0;
    loop {
        let attempt = async {
            for (i, data) in chunk.chunks(WriteFirmwareBuf::MAX_CHUNK_SIZE).enumerate() {
                let offset = (i * WriteFirmwareBuf::MAX_CHUNK_SIZE) as u32;
                send_with_retry(
                    controller,
                    WriteFirmwareBuf::new(offset, data),
                    SEND_TIMEOUT,
                    &format!("send chunk {number} from byte {offset}"),
                )
                .await?;
            }
            send_with_retry(
                controller,
                CheckFirmwareBuf::new(expected_crc),
                SEND_TIMEOUT,
                &format!("verify chunk {number}"),
            )
            .await?;
            send_with_retry(
                controller,
                FlashFirmware::new(flash_offset),
                ARRAY_FLASH_TIMEOUT,
                &format!("write chunk {number}"),
            )
            .await
        }
        .await;
        let Err(e) = attempt else {
            return Ok(());
        };
        pass += 1;
        log!(
            "  [chunk {number}/{total_chunks}] pass {pass}/{} failed: {e:#}",
            CHUNK_RETRY_COUNT + 1
        );
        if pass > CHUNK_RETRY_COUNT {
            return Err(e.context(format!("chunk {number} failed after {pass} full sends")));
        }
        tokio::time::sleep(CHUNK_RETRY_DELAY).await;
    }
}

async fn restart(controller: &Controller) -> anyhow::Result<()> {
    request(controller, GatewayResetArray, ARRAY_RESET_TIMEOUT)
        .await
        .context("restarting devices failed")?;
    let deadline = tokio::time::Instant::now() + ARRAY_REVIVE_TOTAL_BUDGET;
    tokio::time::sleep(ARRAY_RESET_INITIAL_WAIT).await;

    log!("  waiting for devices to come back");
    while let Err(e) = assign_ids(controller).await {
        if tokio::time::Instant::now() >= deadline {
            return Err(e).with_context(|| {
                format!(
                    "devices did not come back within {} s after the restart",
                    ARRAY_REVIVE_TOTAL_BUDGET.as_secs()
                )
            });
        }
        log!("  not back yet ({e})");
        tokio::time::sleep(ARRAY_REVIVE_POLL_INTERVAL).await;
    }
    Ok(())
}

async fn assign_ids(controller: &Controller) -> Result<(), tixel_rs::Error> {
    send(controller, ConfigId, SEND_TIMEOUT).await?;
    let terminal_id = NUM_BLOCKS_PER_LANE as u8;
    send(controller, SyncTerminal { terminal_id }, SEND_TIMEOUT).await?;
    Ok(())
}

async fn read_versions(
    controller: &Controller,
    label: &str,
) -> anyhow::Result<Vec<Vec<FirmwareVersion>>> {
    let versions = send_with_retry(
        controller,
        ReadFirmwareVersion,
        SEND_TIMEOUT,
        "read the current versions",
    )
    .await?;
    for (idx, blocks) in versions.iter().enumerate() {
        let mut distinct = blocks.clone();
        distinct.sort_unstable();
        distinct.dedup();
        let distinct: Vec<_> = distinct.iter().map(ToString::to_string).collect();
        log!("  device {idx}: {label} = {}", distinct.join(", "));
    }
    Ok(versions)
}

async fn send_with_retry<I: ArrayInstruction + Copy>(
    controller: &Controller,
    instruction: I,
    timeout: Duration,
    label: &str,
) -> anyhow::Result<Vec<Vec<I::Response>>> {
    retry(label, || send(controller, instruction, timeout)).await
}

async fn send<I: ArrayInstruction + Copy>(
    controller: &Controller,
    instruction: I,
    timeout: Duration,
) -> Result<Vec<Vec<I::Response>>, tixel_rs::Error> {
    tokio::time::timeout(timeout, controller.array_broadcast(instruction))
        .await
        .map_err(|_| tixel_rs::Error::Timeout)?
}
