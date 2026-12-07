use std::time::Duration;

use tixel_rs::commands::Command;
use tixel_rs::common::ULTRASOUND_PERIOD;
use tixel_rs::{Controller, Frame};
use tixel_rs_firmware_emulator::EmulatorTransport;

use crate::error::EmulatorError;

pub struct Recorder {
    controller: Controller<EmulatorTransport>,
    transport: EmulatorTransport,
}

impl Recorder {
    pub(crate) fn new(
        controller: Controller<EmulatorTransport>,
        transport: EmulatorTransport,
    ) -> Self {
        Self {
            controller,
            transport,
        }
    }

    #[must_use]
    pub const fn controller(&self) -> &Controller<EmulatorTransport> {
        &self.controller
    }

    pub async fn send<C: Command>(&self, cmd: C) -> Result<(), EmulatorError> {
        Ok(self.controller.send(cmd).await?)
    }

    pub async fn send_frame(&self, frame: Frame<'_>) -> Result<(), EmulatorError> {
        let msg_id = self.controller.send_frame(frame).await?;
        Ok(self.controller.collect(msg_id).await?.check()?)
    }

    pub fn tick(&mut self, tick: Duration) -> Result<(), EmulatorError> {
        if tick.is_zero() || !tick.as_nanos().is_multiple_of(ULTRASOUND_PERIOD.as_nanos()) {
            return Err(EmulatorError::InvalidTick);
        }
        self.transport.advance(tick, |_| {});
        Ok(())
    }
}
