use alloc::sync::Arc;
use alloc::vec::Vec;
use core::time::Duration;

use tokio::task::JoinHandle;

use tixel_rs_core::geometry::Geometry;
use tixel_rs_core::protocol::FirmwareVersion;

use crate::commands::Command;
use crate::controller::Controller;
use crate::datagram::Frames;
use crate::error::Error;
use crate::instruction::ReadFirmwareVersion;
use crate::transport::Transport;
use crate::udp::TransportOption;

const HEARTBEAT_MIN_DEADLINE: Duration = Duration::from_millis(100);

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
            tokio::spawn(async move { heartbeat(&controller, period).await })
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
        async move { self.controller.send_frames_streaming(&frames?).await }
    }

    pub async fn read_firmware_version(&mut self) -> Result<Vec<FirmwareVersion>, Error> {
        self.controller.read_firmware_version().await
    }

    pub async fn read_device_info(&mut self) -> Result<Vec<crate::DeviceInfo>, Error> {
        self.controller.read_device_info().await
    }
}

async fn heartbeat<T: Transport>(controller: &Controller<T>, period: Duration) {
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
        if let Err(e) = controller
            .request(ReadFirmwareVersion, period.max(HEARTBEAT_MIN_DEADLINE))
            .await
        {
            tracing::warn!("sending a heartbeat failed: {e}");
        }
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        if let Some(heartbeat) = &self.heartbeat {
            heartbeat.abort();
        }
    }
}

#[cfg(test)]
mod tests {
    use tixel_rs_core::protocol::Tag;

    use crate::test_support::open_chain;

    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_lost_heartbeat_reply_does_not_stop_the_next_beat() {
        let (controller, chain) = open_chain(1).await;
        chain.borrow_mut().silent[0] = true;
        let period = Duration::from_millis(100);

        let _ = tokio::time::timeout(period * 3 + period / 2, heartbeat(&controller, period)).await;

        let beats = chain
            .borrow()
            .sent
            .iter()
            .filter(|&&(tag, _)| tag == Tag::ReadFirmwareVersion)
            .count();
        assert_eq!(beats, 4);
    }
}
