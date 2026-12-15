use anyhow::Result;

use tixel_rs::commands::{ReadSyncStatus, Synchronize};
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::{Controller, TransportOption};

#[tokio::main(flavor = "multi_thread")]
async fn main() -> Result<()> {
    let geometry = Geometry::new(vec![Tixel::default(), Tixel::default()]);
    let controller = Controller::open(&geometry, &TransportOption::default()).await?;

    // ANCHOR: status
    let status = controller.send(ReadSyncStatus).await?.await?;
    for (device, s) in status.iter().enumerate() {
        println!(
            "device {device}: {:?} (stopped by sync loss: {})",
            s.state, s.stopped_by_sync_loss
        );
    }
    // ANCHOR_END: status

    // ANCHOR: synchronize
    controller.send(Synchronize).await?.await?;
    // ANCHOR_END: synchronize

    Ok(())
}
