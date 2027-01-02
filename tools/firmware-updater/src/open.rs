use std::time::Duration;

use tixel_rs::{
    Error, Interface,
    controller::Controller,
    geometry::Geometry,
    udp::{TransportOption, resolve},
};

const OPEN_TIMEOUT: Duration = Duration::from_secs(10);

pub async fn open(geometry: &Geometry, iface: &Interface) -> Result<(String, Controller), Error> {
    tokio::time::timeout(OPEN_TIMEOUT, async {
        let (name, transport) = resolve(iface, &TransportOption::default()).await?;
        let (controller, connection) = Controller::open_with(geometry, transport).await?;
        tokio::spawn(connection.run(None));
        Ok((name, controller))
    })
    .await
    .map_err(|_| Error::Timeout)?
}
