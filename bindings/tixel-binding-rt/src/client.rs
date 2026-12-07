use std::sync::Arc;

use tixel_rs::{Controller, Error, Frames, Geometry, InflightFrames, TransportOption};

#[derive(Clone)]
pub struct Client {
    controller: Arc<Controller>,
    max_inflight: usize,
}

impl Client {
    pub async fn open(geometry: &Geometry, option: &TransportOption) -> Result<Self, Error> {
        Ok(Self {
            controller: Arc::new(Controller::open(geometry, option).await?),
            max_inflight: option.max_inflight.max(1),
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
        for frame in frames {
            let msg_id = self.controller.send_frame(frame).await?;
            self.controller.collect(msg_id).await?.check()?;
        }
        Ok(())
    }

    pub async fn send_streaming(&self, frames: &Frames) -> Result<(), Error> {
        let controller = &*self.controller;
        let mut inflight = InflightFrames::default();
        let mut first_error = None;
        for frame in frames {
            if inflight.len() >= self.max_inflight {
                let oldest = inflight
                    .collect_oldest(controller)
                    .await
                    .and_then(|r| r.expect("inflight is full").check());
                if let Err(e) = oldest {
                    first_error = Some(e);
                    break;
                }
            }
            match controller.send_frame(frame).await {
                Ok(msg_id) => inflight.push(msg_id),
                Err(e) => {
                    first_error = Some(e);
                    break;
                }
            }
        }
        while let Some(oldest) = inflight.collect_oldest(controller).await.transpose() {
            if let Err(e) = oldest.and_then(|r| r.check()) {
                first_error.get_or_insert(e);
            }
        }
        first_error.map_or(Ok(()), Err)
    }
}
