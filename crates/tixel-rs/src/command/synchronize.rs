use super::Command;
use crate::Error;
use crate::controller::Controller;

#[derive(Clone, Copy, Debug)]
pub struct Synchronize;

impl Command for Synchronize {
    type Output = ();

    async fn run(self, c: &Controller) -> Result<(), Error> {
        c.synchronize().await
    }
}
