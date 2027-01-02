use tixel_firmware_protocol::array::instruction;

use super::{Command, ConfigFociTransducers};
use crate::Error;
use crate::controller::Controller;

#[derive(Clone, Copy, Debug)]
pub struct Clear;

impl Command for Clear {
    type Output = ();

    async fn run(self, c: &Controller) -> Result<(), Error> {
        c.array_broadcast(instruction::Clear).await?;
        c.send(ConfigFociTransducers).await
    }
}
