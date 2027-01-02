use std::time::Duration;

use tixel_firmware_protocol::gateway::GatewayInstruction;
use tixel_rs_core::geometry::Geometry;
use tokio::time::timeout;

use crate::command::Command;
use crate::controller::{Controller, DeviceController};
use crate::error::Error;
use crate::udp::{Interface, TransportOption};

pub struct Client {
    interface: String,
    controller: Controller,
    send_timeout: Duration,
}

#[derive(Clone, Debug)]
pub struct ClientOption {
    pub iface: Interface,
    pub heartbeat_interval: Option<Duration>,
    pub open_timeout: Duration,
    pub send_timeout: Duration,
    pub transport: TransportOption,
}

impl Default for ClientOption {
    fn default() -> Self {
        Self {
            iface: Interface::Auto,
            heartbeat_interval: None,
            open_timeout: Duration::from_secs(10),
            send_timeout: Duration::from_secs(5),
            transport: TransportOption::default(),
        }
    }
}

impl Client {
    pub async fn open(geometry: &Geometry, option: ClientOption) -> Result<Self, Error> {
        within(option.open_timeout, Self::open_impl(geometry, option)).await
    }

    async fn open_impl(geometry: &Geometry, option: ClientOption) -> Result<Self, Error> {
        let (interface, transport) = crate::udp::resolve(&option.iface, &option.transport).await?;
        let (controller, connection) = Controller::open_with(geometry, transport).await?;
        tokio::spawn(connection.run(option.heartbeat_interval));
        let client = Self {
            interface,
            controller,
            send_timeout: option.send_timeout,
        };
        client.controller.init().await?;
        Ok(client)
    }

    pub fn interface(&self) -> &str {
        &self.interface
    }

    #[must_use]
    pub fn geometry(&self) -> &Geometry {
        self.controller.geometry()
    }

    pub async fn send<C: Command>(&self, command: C) -> Result<C::Output, Error> {
        within(self.send_timeout, self.controller.send(command)).await
    }

    #[must_use]
    pub fn device(&self, device: usize) -> DeviceClient<'_> {
        DeviceClient {
            controller: self.controller.device(device),
            send_timeout: self.send_timeout,
        }
    }
}

#[derive(Clone, Copy)]
pub struct DeviceClient<'c> {
    controller: DeviceController<'c>,
    send_timeout: Duration,
}

impl DeviceClient<'_> {
    pub async fn send<I: GatewayInstruction>(self, instruction: I) -> Result<I::Response, Error> {
        within(self.send_timeout, self.controller.send(instruction)).await
    }
}

async fn within<T>(
    limit: Duration,
    future: impl Future<Output = Result<T, Error>>,
) -> Result<T, Error> {
    timeout(limit, future).await.map_err(|_| Error::Timeout)?
}
