use std::time::Duration;

use tixel_rs::Controller;
use tixel_rs::commands::Command;
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs_firmware_emulator::EmulatorTransport;
use tokio::runtime::Runtime;

use crate::emulator::{TransState, UnitState, extract_states, extract_unit_states};

const SETTLE: Duration = Duration::from_millis(1);

pub(crate) struct Harness {
    runtime: Runtime,
    transport: EmulatorTransport,
    controller: Controller,
}

impl Harness {
    pub(crate) fn new(num_units: usize) -> Self {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let geometry = Geometry::new((0..num_units).map(|_| Tixel::default()));
        let transport = EmulatorTransport::new(num_units);
        let controller = runtime
            .block_on(async {
                let (controller, connection) =
                    Controller::open_with(&geometry, transport.clone()).await?;
                tokio::spawn(connection.run(None));
                controller.init().await?;
                Ok::<_, tixel_rs::Error>(controller)
            })
            .unwrap();
        transport.advance(SETTLE, |_| {});
        Self {
            runtime,
            transport,
            controller,
        }
    }

    pub(crate) fn send<C: Command>(&mut self, cmd: C) {
        self.runtime
            .block_on(async { self.controller.send(cmd).await })
            .unwrap();
        self.transport.advance(SETTLE, |_| {});
    }

    pub(crate) fn states(&self, mod_enabled: bool) -> Vec<TransState> {
        self.transport
            .with_chain(|chain| extract_states(chain.units(), mod_enabled))
    }

    pub(crate) fn unit_states(&self) -> Vec<UnitState> {
        self.transport
            .with_chain(|chain| extract_unit_states(chain.units()))
    }
}
