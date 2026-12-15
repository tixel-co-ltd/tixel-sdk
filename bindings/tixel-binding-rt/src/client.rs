use std::sync::Arc;

use tixel_rs::{Controller, Error, Frames, Geometry, TransportOption};

#[derive(Clone)]
pub struct Client {
    controller: Arc<Controller>,
}

impl Client {
    pub async fn open(geometry: &Geometry, option: &TransportOption) -> Result<Self, Error> {
        Ok(Self {
            controller: Arc::new(Controller::open(geometry, option).await?),
        })
    }

    #[must_use]
    pub fn controller(&self) -> &Controller {
        &self.controller
    }

    #[must_use]
    pub fn num_devices(&self) -> usize {
        self.controller.num_devices()
    }

    #[must_use]
    pub fn geometry(&self) -> &Geometry {
        self.controller.geometry()
    }

    pub async fn send(&self, frames: &Frames) -> Result<(), Error> {
        self.controller.send(frames).await
    }

    pub async fn submit<'a>(
        &'a self,
        frames: &'a Frames,
    ) -> Result<impl Future<Output = Result<(), Error>> + use<'a>, Error> {
        self.controller.submit(frames).await
    }
}
