use std::time::Duration;

use tixel_firmware_protocol::gateway;

use super::Command;
use crate::Error;
use crate::controller::Controller;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ConfigFailsafe {
    pub host_timeout: Option<Duration>,
    pub sync_timeout: Option<Duration>,
}

impl Command for ConfigFailsafe {
    type Output = ();

    async fn run(self, c: &Controller) -> Result<(), Error> {
        let millis = |timeout: Option<Duration>| {
            timeout
                .map_or(0, |t| t.as_millis().clamp(1, u32::MAX.into()) as u32)
                .into()
        };
        c.send(gateway::instruction::ConfigFailsafe {
            host_timeout_ms: millis(self.host_timeout),
            sync_timeout_ms: millis(self.sync_timeout),
        })
        .await?;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ReadFailsafe;

impl Command for ReadFailsafe {
    type Output = Vec<bool>;

    async fn run(self, c: &Controller) -> Result<Vec<bool>, Error> {
        let statuses = c.send(gateway::instruction::ReadFailsafe).await?;
        Ok(statuses.iter().map(|status| status.tripped()).collect())
    }
}
