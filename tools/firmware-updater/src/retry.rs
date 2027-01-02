use std::future::Future;
use std::time::Duration;

use anyhow::{Result, anyhow};
use tixel_rs::{command::Command, controller::Controller};

use crate::report::log;

const RETRY_COUNT: usize = 5;
const RETRY_DELAY_BASE: Duration = Duration::from_millis(100);
const RETRY_DELAY_MAX: Duration = Duration::from_secs(2);

pub(crate) async fn send_with_retry<C: Command>(
    controller: &Controller,
    make_request: impl Fn() -> C,
    timeout: Duration,
    label: &str,
) -> Result<C::Output> {
    retry(label, || request(controller, make_request(), timeout)).await
}

pub(crate) async fn request<C: Command>(
    controller: &Controller,
    request: C,
    timeout: Duration,
) -> Result<C::Output, tixel_rs::Error> {
    tokio::time::timeout(timeout, controller.send(request))
        .await
        .map_err(|_| tixel_rs::Error::Timeout)?
}

pub(crate) async fn retry<O, F>(label: &str, mut send: impl FnMut() -> F) -> Result<O>
where
    F: Future<Output = Result<O, tixel_rs::Error>>,
{
    let mut last_err: Option<tixel_rs::Error> = None;
    for attempt in 0..=RETRY_COUNT {
        match send().await {
            Ok(out) => return Ok(out),
            Err(e) => {
                let code = match &e {
                    tixel_rs::Error::DeviceError { kind, .. } => {
                        format!(" (code {:#04x})", u8::from(*kind))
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
                    tokio::time::sleep(
                        (RETRY_DELAY_BASE * 2u32.saturating_pow(attempt as u32))
                            .min(RETRY_DELAY_MAX),
                    )
                    .await;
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
