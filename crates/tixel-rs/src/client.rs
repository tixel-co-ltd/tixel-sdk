use std::ops::Deref;

use tixel_rs_core::geometry::Geometry;

use crate::controller::Controller;
use crate::error::Error;
use crate::udp::TransportOption;

pub struct Client {
    controller: Controller,
}

impl Client {
    pub async fn open(geometry: &Geometry, option: &TransportOption) -> Result<Self, Error> {
        let transport = crate::udp::resolve(option).await?;
        let (controller, connection) = Controller::open_with(geometry, transport).await?;
        tokio::spawn(connection.run(option.heartbeat_interval));
        let client = Self { controller };
        if option.init_on_open {
            client.init().await?;
        }
        Ok(client)
    }
}

impl Deref for Client {
    type Target = Controller;

    fn deref(&self) -> &Controller {
        &self.controller
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use tixel_rs_core::protocol::Tag;

    use crate::commands::{Clear, ReadFirmwareVersion as ReadVersion, Synchronize};
    use crate::test_support::open_chain_with;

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
    async fn heartbeats_keep_their_period_without_replies() {
        let period = Duration::from_millis(100);
        let option = TransportOption {
            init_on_open: false,
            heartbeat_interval: Some(period),
            ..TransportOption::default()
        };
        let (_controller, chain) = open_chain_with(1, &option).await;
        chain.borrow_mut().silent[0] = true;

        tokio::time::sleep(period * 3 + period / 2).await;

        let beats = chain
            .borrow()
            .sent
            .iter()
            .filter(|&&(tag, _)| tag == Tag::ReadFirmwareVersion)
            .count();
        assert_eq!(beats, 4);
    }
}
