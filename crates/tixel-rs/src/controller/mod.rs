mod connection;
pub(crate) mod open;
mod send;
mod sync;

pub use connection::Connection;
pub(crate) use connection::Payload;
pub use open::{DiscoveryError, UnitEntry};
pub use send::DeviceController;
use tixel_firmware_protocol::{
    array::{self, NUM_BLOCKS_PER_LANE},
    gateway::instruction::GatewayResetArray,
};

use std::vec::Vec;

use tixel_rs_core::geometry::Geometry;
use tokio::sync::mpsc;

use crate::command::{Clear, ConfigFailsafe, ConfigFociTransducers};
use crate::error::Error;
use crate::transport::Transport;
use connection::Message;

pub struct Controller {
    geometry: Geometry,
    units: Vec<UnitEntry>,
    outbox: mpsc::Sender<Message>,
}

impl Controller {
    pub async fn open_with<T: Transport>(
        geometry: &Geometry,
        transport: T,
    ) -> Result<(Self, Connection<T>), Error> {
        let (units, msg_id) = open::open(&transport, geometry.num_devices()).await?;
        let (outbox, inbox) = mpsc::channel(1);
        let connection = Connection::new(
            transport,
            units.iter().map(|unit| unit.addr).collect(),
            inbox,
            msg_id,
        );
        let controller = Self {
            geometry: geometry.clone(),
            units,
            outbox,
        };
        Ok((controller, connection))
    }

    pub async fn init(&self) -> Result<(), Error> {
        if let Err(e) = self.assign_ids_with_retry().await {
            tracing::warn!("restarting the devices: {e}");
            self.send(GatewayResetArray).await?;
            self.assign_ids_with_retry().await?;
        }
        self.send(Clear).await?;
        self.send(ConfigFailsafe::default()).await?;
        self.wait_clocks_converged().await?;
        self.synchronize().await?;
        self.send(ConfigFociTransducers).await
    }

    async fn assign_ids_with_retry(&self) -> Result<(), Error> {
        for _ in 0..NUM_BLOCKS_PER_LANE {
            match self.assign_ids().await {
                Err(Error::DeviceError { .. }) => {}
                result => return result,
            }
        }
        self.assign_ids().await
    }

    async fn assign_ids(&self) -> Result<(), Error> {
        self.array_broadcast(array::instruction::ConfigId).await?;
        self.array_broadcast(array::instruction::SyncTerminal {
            terminal_id: NUM_BLOCKS_PER_LANE as u8,
        })
        .await?;
        Ok(())
    }

    #[must_use]
    pub fn geometry(&self) -> &Geometry {
        &self.geometry
    }

    #[doc(hidden)]
    #[must_use]
    pub fn units(&self) -> &[UnitEntry] {
        &self.units
    }
}
