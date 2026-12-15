use alloc::sync::Arc;
use core::time::Duration;

use tokio::task::JoinHandle;

use tixel_rs_core::geometry::Geometry;

use crate::commands::{Request, ToAll};
use crate::controller::{Controller, DeviceController};
use crate::error::Error;
use crate::instruction::ReadFirmwareVersion;
use crate::transport::Transport;
use crate::udp::{TokioUdpTransport, TransportOption};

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

    #[must_use]
    pub fn device(&self, device: usize) -> DeviceController<'_, TokioUdpTransport> {
        self.controller.device(device)
    }

    pub async fn send<R: Request + ToAll>(&self, request: R) -> Result<R::Output, Error> {
        self.controller.send(request).await
    }

    pub async fn submit<R: Request + ToAll>(
        &self,
        request: R,
    ) -> Result<impl Future<Output = Result<R::Output, Error>>, Error> {
        self.controller.submit(request).await
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        if let Some(heartbeat) = &self.heartbeat {
            heartbeat.abort();
        }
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
        let deadline = period.max(HEARTBEAT_MIN_DEADLINE);
        match tokio::time::timeout(deadline, controller.request(ReadFirmwareVersion)).await {
            Ok(Ok(_)) => {}
            Ok(Err(e)) => tracing::warn!("sending a heartbeat failed: {e}"),
            Err(_) => tracing::warn!("sending a heartbeat failed: {}", Error::Timeout),
        }
    }
}

#[cfg(test)]
mod tests {
    use tixel_rs_core::protocol::Tag;

    use crate::commands::{Clear, ReadFirmwareVersion as ReadVersion, Synchronize};
    use crate::test_support::open_chain;

    use super::*;

    #[test]
    fn send_futures_can_be_spawned() {
        fn spawnable<F: Future + Send>(_: F) {}
        let _ = |client: Arc<Client>| {
            spawnable(async move {
                client.send(Clear).await?;
                client.send(Synchronize).await?;
                client.send(ReadVersion).await
            })
        };
    }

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
