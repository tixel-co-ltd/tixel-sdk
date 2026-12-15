use std::time::Duration;

use anyhow::{Context, Result, bail};
use bytes::Bytes;
use tixel_firmware_bundle::FirmwareSection;
use tixel_rs::value::{LoopBehavior, PatternBank};
use tixel_rs::{Controller, Transport, geometry::Tixel, instruction};
use tixel_rs_core::protocol::FirmwareVersion;

use crate::flash::{FlashTarget, flash_image, recovery_hint};
use crate::report::{self, log};
use crate::retry::{request, request_to, retry, send_with_retry};
use crate::{RESTART_WEIGHT, SEND_TIMEOUT, UPDATE_FIRMWARE_TIMEOUT, chunks, folded, triple_eq};

const ARRAY_FLASH_TIMEOUT: Duration = Duration::from_secs(10);
pub(crate) const ARRAY_INIT_TIMEOUT: Duration = Duration::from_secs(10);
const ARRAY_REVERT_WAIT: Duration = Duration::from_secs(10);
const LEGACY_SAFE_SILENCE_DIVIDER: u16 = 10;
const DRIVE_SETTLE_DELAY: Duration = Duration::from_millis(50);

pub(crate) async fn update_array<L: Transport>(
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

    let already_up_to_date = current
        .iter()
        .flatten()
        .all(|v| triple_eq(*v, section.version));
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
    request(
        driver,
        instruction::ArrayUpdateFirmware,
        UPDATE_FIRMWARE_TIMEOUT,
    )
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
    if !new_versions
        .iter()
        .flatten()
        .all(|v| triple_eq(*v, section.version))
    {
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
            request_to(
                driver,
                idx,
                instruction::GatewayResetArray,
                ARRAY_FLASH_TIMEOUT,
            )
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
