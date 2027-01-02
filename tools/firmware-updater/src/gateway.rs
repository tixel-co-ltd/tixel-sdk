use std::{num::NonZeroUsize, time::Duration};

use anyhow::Context;
use crc::Crc;
use tixel_firmware_bundle::FirmwareSection;
use tixel_firmware_protocol::gateway::instruction::{
    GatewayCheckFirmwareBuf, GatewayCommitFirmwareUpdate, GatewayFlashFirmware, GatewayReboot,
    GatewayUpdateFirmware, GatewayWriteFirmwareBuf,
    ReadFirmwareVersion as GatewayReadFirmwareVersion,
};
use tixel_firmware_protocol::params::CRC32_ALGORITHM;
use tixel_rs::{
    FirmwareVersion, Interface,
    controller::Controller,
    geometry::{Geometry, Tixel},
};

use crate::{
    SEND_TIMEOUT, UPDATE_FIRMWARE_TIMEOUT,
    open::open,
    report::{self, log},
    retry::{request, retry, send_with_retry},
};

const CHUNK_CRC32: Crc<u32> = Crc::<u32>::new(&CRC32_ALGORITHM);
const CHUNK_RETRY_COUNT: usize = 3;
const CHUNK_RETRY_DELAY: Duration = Duration::from_secs(1);

const GATEWAY_FLASH_TIMEOUT: Duration = Duration::from_secs(5);
const GATEWAY_RESET_INITIAL_WAIT: Duration = Duration::from_secs(30);
const GATEWAY_REVIVE_POLL_INTERVAL: Duration = Duration::from_secs(1);
const GATEWAY_REVIVE_TOTAL_BUDGET: Duration = Duration::from_secs(60);

pub async fn update_gateway(
    iface: Interface,
    devices: NonZeroUsize,
    target_version: FirmwareVersion,
    firmware: &FirmwareSection,
    force: bool,
) -> anyhow::Result<()> {
    log!("Step 2/2: target version {target_version}");

    if firmware.binary.is_empty() || firmware.binary.len() > 512 * 1024 {
        anyhow::bail!("Firmware size is invalid: {}", firmware.binary.len());
    }

    log!("Step 2/2: reading the current versions");

    let devices = devices.get();

    let geometry = Geometry::new(vec![Tixel::default(); devices]);

    let (name, controller) = open(&geometry, &iface).await?;
    let iface = Interface::from(name);

    let current = send_with_retry(
        &controller,
        || GatewayReadFirmwareVersion,
        SEND_TIMEOUT,
        "read the current versions",
    )
    .await?;
    for (idx, v) in current.iter().enumerate() {
        log!("  device {idx}: now = {v}");
    }

    let controller = if current.iter().all(|v| *v == target_version) {
        log!(
            "Every device already runs the bundle version; confirming it in case a previous run stopped before finishing"
        );
        send_with_retry(
            &controller,
            || GatewayCommitFirmwareUpdate,
            GATEWAY_FLASH_TIMEOUT,
            "confirm the installed firmware",
        )
        .await?;
        if !force {
            log!("Step 2/2: every device already runs the bundle version; nothing to do.");
            return Ok(());
        }
        log!("--force given; updating despite version match.");
        controller
    } else {
        log!(
            "Not every device runs the bundle version; restarting the devices, so that an unfinished update rolls back before writing"
        );

        request(&controller, GatewayReboot, UPDATE_FIRMWARE_TIMEOUT)
            .await
            .context("restarting devices failed")?;
        drop(controller);

        tokio::time::sleep(GATEWAY_RESET_INITIAL_WAIT).await;

        log!("  waiting for devices to come back");

        reconnect(&geometry, &iface).await?
    };

    {
        use tixel_firmware_protocol::gateway::FIRMWARE_BUF_SIZE;
        const PAD_BYTE: u8 = 0xFF;

        let mut image = firmware.binary.to_vec();
        image.resize(
            firmware.binary.len().next_multiple_of(FIRMWARE_BUF_SIZE),
            PAD_BYTE,
        );
        let total_chunks = image.len() / FIRMWARE_BUF_SIZE;
        log!(
            "Step [2/2]: writing {} bytes in {} 4KB chunk(s)",
            image.len(),
            total_chunks
        );
        let bar = report::progress(total_chunks);
        for (chunk_idx, chunk) in image.chunks(FIRMWARE_BUF_SIZE).enumerate() {
            let flash_offset = (chunk_idx * FIRMWARE_BUF_SIZE) as u32;
            flash_chunk(&controller, chunk_idx, total_chunks, chunk, flash_offset)
                .await
                .with_context(|| format!("Writing stopped at chunk {}/{}; {} chunk(s) were written. Re-run tixel-firmware-updater --force to start over from chunk 1.", chunk_idx + 1, total_chunks, chunk_idx))?;
            log!("  Chunk {}/{} written", chunk_idx + 1, total_chunks);
            bar.inc(1);
        }
    }

    {
        log!("Restarting {devices} device(s) into the new firmware");

        request(&controller, GatewayUpdateFirmware, UPDATE_FIRMWARE_TIMEOUT)
            .await
            .context("restarting devices failed")?;
        drop(controller);

        tokio::time::sleep(GATEWAY_RESET_INITIAL_WAIT).await;

        let controller = reconnect(&geometry, &iface).await?;

        let current = send_with_retry(
            &controller,
            || GatewayReadFirmwareVersion,
            SEND_TIMEOUT,
            "read the current versions",
        )
        .await?;
        for (idx, v) in current.iter().enumerate() {
            log!("  device {idx}: after the update = {v}");
        }

        if !current.iter().all(|&v| v == target_version) {
            anyhow::bail!(
                "Firmware version mismatch after the update; not confirming it. The next restart rolls it back to the previous firmware, and a re-run restarts it before writing."
            );
        }
        if force {
            log!("  --force specified; cannot verify if the firmware was actually updated");
        }

        log!("  confirming the new firmware");
        retry("confirm the new firmware on devices", || {
            request(
                &controller,
                GatewayCommitFirmwareUpdate,
                GATEWAY_FLASH_TIMEOUT,
            )
        })
        .await?;
    }

    log!("Step 2/2 complete.");

    Ok(())
}

async fn flash_chunk(
    controller: &Controller,
    chunk_idx: usize,
    total_chunks: usize,
    chunk: &[u8],
    flash_offset: u32,
) -> anyhow::Result<()> {
    let expected_crc = CHUNK_CRC32.checksum(chunk);
    let mut last_err: Option<anyhow::Error> = None;
    for pass in 0..=CHUNK_RETRY_COUNT {
        let attempt = async {
            let mut offset: u32 = 0;
            while (offset as usize) < chunk.len() {
                let end =
                    (offset as usize + GatewayWriteFirmwareBuf::MAX_CHUNK_SIZE).min(chunk.len());
                let data = &chunk[offset as usize..end];
                send_with_retry(
                    controller,
                    || GatewayWriteFirmwareBuf::new(offset, data),
                    SEND_TIMEOUT,
                    &format!("send chunk {} from byte {offset}", chunk_idx + 1),
                )
                .await?;
                offset = end as u32;
            }

            send_with_retry(
                controller,
                || GatewayCheckFirmwareBuf::new(expected_crc),
                SEND_TIMEOUT,
                &format!("verify chunk {}", chunk_idx + 1),
            )
            .await?;
            send_with_retry(
                controller,
                || GatewayFlashFirmware::new(flash_offset),
                GATEWAY_FLASH_TIMEOUT,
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

async fn reconnect(geometry: &Geometry, iface: &Interface) -> anyhow::Result<Controller> {
    let deadline = std::time::Instant::now() + GATEWAY_REVIVE_TOTAL_BUDGET;
    let mut attempt = 0usize;
    loop {
        attempt += 1;
        match open(geometry, iface).await {
            Ok((_, controller)) => return Ok(controller),
            Err(e) => {
                if std::time::Instant::now() >= deadline {
                    return Err(anyhow::anyhow!(
                        "devices did not come back within {} s after the restart",
                        GATEWAY_REVIVE_TOTAL_BUDGET.as_secs()
                    ));
                }
                log!(
                    "  attempt {}: not back yet ({:#}); retrying in {} ms",
                    attempt,
                    e,
                    GATEWAY_REVIVE_POLL_INTERVAL.as_millis()
                );
                tokio::time::sleep(GATEWAY_REVIVE_POLL_INTERVAL).await;
            }
        }
    }
}
