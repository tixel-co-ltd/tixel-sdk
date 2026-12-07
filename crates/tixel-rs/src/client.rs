use alloc::sync::Arc;
use alloc::vec::Vec;
use core::time::Duration;

use tokio::task::JoinHandle;

use tixel_rs_core::geometry::Geometry;
use tixel_rs_core::protocol::FirmwareVersion;

use crate::commands::Command;
use crate::controller::{Controller, InflightFrames};
use crate::datagram::Frames;
use crate::error::Error;
use crate::udp::TransportOption;

pub struct Client {
    controller: Arc<Controller>,
    heartbeat: Option<JoinHandle<()>>,
}

impl Client {
    pub async fn open(geometry: &Geometry, option: &TransportOption) -> Result<Self, Error> {
        Ok(Self::new(
            Arc::new(Controller::open(geometry, option).await?),
            option.heartbeat_interval,
        ))
    }

    fn new(controller: Arc<Controller>, heartbeat_interval: Option<Duration>) -> Self {
        let heartbeat = heartbeat_interval.map(|period| {
            let controller = Arc::clone(&controller);
            tokio::spawn(async move {
                let mut interval = (period != Duration::ZERO).then(|| {
                    let mut interval = tokio::time::interval(period);
                    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
                    interval
                });
                loop {
                    if let Some(interval) = &mut interval {
                        interval.tick().await;
                    } else {
                        tokio::task::yield_now().await;
                    }
                    if let Err(e) = controller.read_firmware_version().await {
                        tracing::warn!("sending a heartbeat failed: {e}");
                    }
                }
            })
        });
        Self {
            controller,
            heartbeat,
        }
    }

    #[must_use]
    pub fn controller(&self) -> &Arc<Controller> {
        &self.controller
    }

    #[must_use]
    pub fn num_devices(&self) -> usize {
        self.controller.num_devices()
    }

    #[must_use]
    pub fn geometry(&self) -> &Geometry {
        self.controller.geometry()
    }

    pub fn send<C: Command>(
        &mut self,
        cmd: C,
    ) -> impl Future<Output = Result<(), Error>> + use<'_, C> {
        self.controller.send(cmd)
    }

    pub fn send_streaming<C: Command>(
        &mut self,
        cmd: C,
    ) -> impl Future<Output = Result<(), Error>> + use<'_, C> {
        let frames = Frames::encode(self.controller.geometry(), cmd);
        async move {
            let frames = frames?;
            let controller = &*self.controller;
            let max_inflight = controller.max_inflight().max(1);
            let mut inflight = InflightFrames::default();
            let mut first_error = None;
            for frame in &frames {
                if inflight.len() >= max_inflight {
                    let oldest = inflight
                        .collect_oldest(controller)
                        .await
                        .and_then(|r| r.expect("inflight is full").check());
                    if let Err(e) = oldest {
                        first_error = Some(e);
                        break;
                    }
                }
                match controller.send_frame(frame).await {
                    Ok(msg_id) => inflight.push(msg_id),
                    Err(e) => {
                        first_error = Some(e);
                        break;
                    }
                }
            }
            while let Some(oldest) = inflight.collect_oldest(controller).await.transpose() {
                if let Err(e) = oldest.and_then(|r| r.check()) {
                    first_error.get_or_insert(e);
                }
            }
            first_error.map_or(Ok(()), Err)
        }
    }

    pub async fn read_firmware_version(&mut self) -> Result<Vec<FirmwareVersion>, Error> {
        self.controller.read_firmware_version().await
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        if let Some(heartbeat) = &self.heartbeat {
            heartbeat.abort();
        }
    }
}
