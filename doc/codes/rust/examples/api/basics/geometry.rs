use tixel_rs::geometry::{Geometry, Point3, Tixel, UnitQuaternion};

fn main() {
    // ANCHOR: api
    Geometry::new(vec![Tixel::new(
        Point3::origin(),
        UnitQuaternion::identity(),
    )]);
    // ANCHOR_END: api

    let geometry = Geometry::new(vec![Tixel::default()]);

    // ANCHOR: access
    let num_devices = geometry.num_devices();
    let total_transducers = geometry.num_transducers();
    let array_center = geometry.center();

    for device in &geometry {
        let _ = device;
    }

    let first = &geometry[0];
    // ANCHOR_END: access

    let device = &geometry[0];
    // ANCHOR: device
    let idx = device.idx();
    let num_transducers = device.num_transducers();
    let center = device.center();
    let rotation = device.rotation();
    let x = device.x_direction();
    let y = device.y_direction();
    let axial = device.axial_direction();
    let positions = device.positions();
    let pos0 = device.position(0);
    let local = device.to_local(center);
    // ANCHOR_END: device

    let _ = (num_devices, total_transducers, array_center, first);
    let _ = (
        idx,
        num_transducers,
        center,
        rotation,
        x,
        y,
        axial,
        positions,
        pos0,
        local,
    );
}
