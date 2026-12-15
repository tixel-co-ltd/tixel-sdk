use std::future::Future;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use bytes::Bytes;
use tixel_firmware_bundle::FirmwareSection;
use tixel_rs::commands::{Request, ToOne};
use tixel_rs::{Controller, Transport, instruction};
use tixel_rs_core::protocol::FirmwareVersion;

use crate::flash::{FlashTarget, flash_image, recovery_hint};
use crate::report::{self, log};
use crate::retry::{request_to, retry, send_with_retry};
use crate::{RESTART_WEIGHT, SEND_TIMEOUT, UPDATE_FIRMWARE_TIMEOUT, triple_eq};

const GATEWAY_FLASH_TIMEOUT: Duration = Duration::from_secs(5);
const GATEWAY_RESET_INITIAL_WAIT: Duration = Duration::from_secs(10);
const GATEWAY_REVIVE_POLL_INTERVAL: Duration = Duration::from_secs(1);
const GATEWAY_REVIVE_TOTAL_BUDGET: Duration = Duration::from_secs(60);

pub(crate) async fn update_gateway<L, O, F>(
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

    let driver = if current.iter().all(|v| triple_eq(*v, section.version)) {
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
        request_to(&driver, idx, instruction::ReadFirmwareVersion, SEND_TIMEOUT)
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
        request_to(
            &driver,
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
    I: Request + ToOne,
{
    report::status(format_args!("Step 2/2: restarting device {idx}"));
    request_to(&driver, idx, reboot, UPDATE_FIRMWARE_TIMEOUT)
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
