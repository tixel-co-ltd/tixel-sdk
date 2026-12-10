use std::f32::consts::FRAC_PI_2;

use anyhow::Result;

use tixel_rs::commands::{Clear, SetSilencer, Synchronize};
use tixel_rs::geometry::{Geometry, Point3, Tixel, UnitQuaternion, Vector3};
use tixel_rs::{Controller, TransportOption};

#[tokio::main]
async fn main() -> Result<()> {
    // ANCHOR: translation
    let geometry = Geometry::new(vec![
        Tixel::new(Point3::origin(), UnitQuaternion::identity()),
        Tixel::new(
            Point3::new(Tixel::DEVICE_WIDTH, 0.0, 0.0),
            UnitQuaternion::identity(),
        ),
    ]);
    // ANCHOR_END: translation

    // ANCHOR: global
    Geometry::new(vec![
        Tixel::new(
            Point3::new(-Tixel::DEVICE_WIDTH, 0.0, 0.0),
            UnitQuaternion::identity(),
        ),
        Tixel::new(Point3::origin(), UnitQuaternion::identity()),
    ]);
    // ANCHOR_END: global

    // ANCHOR: rotation
    Geometry::new(vec![
        Tixel::new(Point3::origin(), UnitQuaternion::identity()),
        Tixel::new(
            Point3::new(0.0, 0.0, Tixel::DEVICE_WIDTH),
            UnitQuaternion::from_axis_angle(&Vector3::y_axis(), FRAC_PI_2),
        ),
    ]);
    // ANCHOR_END: rotation

    // ANCHOR: synchronize
    let controller = Controller::open(&geometry, &TransportOption::default()).await?;
    controller.send(Clear).await?;
    controller.send(Synchronize).await?;
    controller.send(SetSilencer::default()).await?;
    // ANCHOR_END: synchronize

    Ok(())
}
