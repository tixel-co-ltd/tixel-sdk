use anyhow::Result;

use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::{Controller, Error, RealignError, TransportOption};

#[tokio::main(flavor = "multi_thread")]
async fn main() -> Result<()> {
    let geometry = Geometry::new(vec![Tixel::default(), Tixel::default()]);
    let controller = Controller::open(&geometry, &TransportOption::default()).await?;

    // ANCHOR: status
    for (unit, s) in controller.read_sync_status().await?.iter().enumerate() {
        println!(
            "unit {unit}: {:?} (stopped by sync loss: {})",
            s.state, s.stopped_by_sync_loss
        );
    }
    // ANCHOR_END: status

    // ANCHOR: realign
    match controller.realign().await {
        Ok(()) => {}
        Err(Error::Realign(RealignError::NotLocked { unit, state })) => {
            println!("unit {unit} is not locked yet: {state:?}");
        }
        Err(e) => return Err(e.into()),
    }
    // ANCHOR_END: realign

    Ok(())
}
