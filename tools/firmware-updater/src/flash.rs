use std::time::Duration;

use anyhow::{Context, Result};
use bytes::Bytes;
use crc::{CRC_32_ISCSI, Crc};
use tixel_rs::commands::{Request, ToAll};
use tixel_rs::{Controller, Transport};

use crate::SEND_TIMEOUT;
use crate::report::{self, log};
use crate::retry::send_with_retry;

pub(crate) const FIRMWARE_BUF_SIZE: usize = 4 * 1024;
const PAD_BYTE: u8 = 0xFF;
const CHUNK_CRC32: Crc<u32> = Crc::<u32>::new(&CRC_32_ISCSI);
const CHUNK_RETRY_COUNT: usize = 3;
const CHUNK_RETRY_DELAY: Duration = Duration::from_secs(1);

pub(crate) trait FlashTarget {
    const STEP: &'static str;
    const FLASH_TIMEOUT: Duration;
    const MAX_RAM_CHUNK: usize;

    type WriteBuf: Request + ToAll;
    type CheckBuf: Request + ToAll;
    type Flash: Request + ToAll;

    fn write_buf(offset: u32, data: Bytes) -> Self::WriteBuf;
    fn check_buf(expected_crc: u32) -> Self::CheckBuf;
    fn flash(offset: u32) -> Self::Flash;
    fn recovery_hint(chunk_idx: usize, total_chunks: usize) -> String;
}

pub(crate) fn recovery_hint(chunk_idx: usize, total_chunks: usize) -> String {
    format!(
        "Writing stopped at chunk {}/{}; {} chunk(s) were written. The new firmware was never \
         started, so the devices still run their previous firmware and nothing needs repairing — \
         re-run tixel-firmware-updater --force to start over from chunk 1.",
        chunk_idx + 1,
        total_chunks,
        chunk_idx
    )
}

fn padded(binary: &[u8]) -> Vec<u8> {
    let mut padded = binary.to_vec();
    padded.resize(binary.len().next_multiple_of(FIRMWARE_BUF_SIZE), PAD_BYTE);
    padded
}

pub(crate) async fn flash_image<T: FlashTarget, L: Transport>(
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

#[cfg(test)]
mod tests {
    use super::*;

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
