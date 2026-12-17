use std::future::Future;

use tixel_rs_core::protocol::{MAX_PAYLOAD_SIZE, Tag};
use tokio::sync::oneshot;

use super::connection::{Message, Payloads, Replies};
use super::{Controller, frame_tag};
use crate::commands::{Decode, Distribution, Request, ToAll, ToOne};
use crate::datagram::{Frame, Frames};
use crate::error::{Error, PayloadError};
use crate::instruction::RxFrame;

#[derive(Clone, Copy)]
pub struct DeviceController<'c> {
    controller: &'c Controller,
    device: usize,
}

impl Controller {
    pub async fn send<R: Request + ToAll>(&self, request: R) -> Result<R::Output, Error> {
        self.submit(request).await?.await
    }

    pub async fn submit<R: Request + ToAll>(
        &self,
        request: R,
    ) -> Result<impl Future<Output = Result<R::Output, Error>>, Error> {
        let (pending, mut decode) = self.dispatch(request, None).await?;
        let num_units = self.units.len();
        Ok(async move {
            let replies = collect(pending, num_units)
                .await?
                .into_iter()
                .enumerate()
                .map(|(device, frames)| decode(device, frames))
                .collect::<Result<Vec<_>, Error>>()?;
            R::gather(replies)
        })
    }

    #[must_use]
    pub fn device(&self, device: usize) -> DeviceController<'_> {
        assert!(
            device < self.units.len(),
            "device index {device} is out of range for {} devices",
            self.units.len()
        );
        DeviceController {
            controller: self,
            device,
        }
    }

    async fn dispatch<R: Request>(
        &self,
        request: R,
        device: Option<usize>,
    ) -> Result<(Vec<oneshot::Receiver<Replies>>, impl Decode<R::Reply>), Error> {
        let (frames, decode) = Frames::encode_request(&self.geometry, request)?;
        let mut pending = Vec::with_capacity(frames.len());
        for frame in &frames {
            let (tag, payloads) = round(frame, device)?;
            let (reply, replies) = oneshot::channel();
            self.outbox
                .send(Message {
                    tag,
                    payloads,
                    reply,
                })
                .await
                .map_err(|_| Error::ConnectionClosed)?;
            pending.push(replies);
        }
        Ok((pending, decode))
    }
}

fn round(frame: Frame<'_>, device: Option<usize>) -> Result<(Tag, Payloads), Error> {
    let (tag, payloads) = match (device, frame.distribution()) {
        (Some(device), _) => {
            let datagram = frame.datagram_for(device);
            (
                datagram.tag,
                Payloads::Unit(device, datagram.payload.clone()),
            )
        }
        (None, Distribution::Broadcast) => (
            frame_tag(frame),
            Payloads::Broadcast(frame.datagrams()[0].payload.clone()),
        ),
        (None, Distribution::PerDevice) => (
            frame_tag(frame),
            Payloads::PerUnit(frame.datagrams().to_vec()),
        ),
    };
    let len = match &payloads {
        Payloads::Broadcast(payload) | Payloads::Unit(_, payload) => payload.len(),
        Payloads::PerUnit(datagrams) => datagrams
            .iter()
            .map(|d| d.payload().len())
            .max()
            .unwrap_or(0),
    };
    if len > MAX_PAYLOAD_SIZE {
        return Err(PayloadError::PayloadTooLarge { len }.into());
    }
    Ok((tag, payloads))
}

async fn collect(
    pending: Vec<oneshot::Receiver<Replies>>,
    num_units: usize,
) -> Result<Vec<Vec<RxFrame>>, Error> {
    let mut replies: Vec<Vec<RxFrame>> = (0..num_units).map(|_| Vec::new()).collect();
    for round in pending {
        for (unit, frame) in round.await.map_err(|_| Error::ConnectionClosed)?? {
            replies[unit].push(frame);
        }
    }
    Ok(replies)
}

impl<'c> DeviceController<'c> {
    pub async fn send<R: Request + ToOne>(self, request: R) -> Result<R::Reply, Error> {
        self.submit(request).await?.await
    }

    pub async fn submit<R: Request + ToOne>(
        self,
        request: R,
    ) -> Result<impl Future<Output = Result<R::Reply, Error>> + use<'c, R>, Error> {
        let (pending, mut decode) = self.controller.dispatch(request, Some(self.device)).await?;
        let num_units = self.controller.units.len();
        Ok(async move {
            let mut replies = collect(pending, num_units).await?;
            decode(self.device, std::mem::take(&mut replies[self.device]))
        })
    }
}

#[cfg(test)]
mod tests {
    use bytes::Bytes;
    use tixel_rs_core::protocol::{ErrorKind, Tag};

    use crate::commands::ReadDeviceInfo;
    use crate::instruction::Echo;
    use crate::test_support::open_chain;

    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_device_send_returns_the_reply_of_that_unit() {
        let (controller, _) = open_chain(3).await;

        let echoed = controller
            .device(2)
            .send(Echo::new(Bytes::from_static(&[9])))
            .await
            .unwrap();

        assert_eq!(echoed, Bytes::from_static(&[9]));
    }

    #[tokio::test(start_paused = true)]
    async fn a_gateway_error_fails_device_info() {
        let (controller, chain) = open_chain(2).await;
        chain.borrow_mut().failing_tag = Some((Tag::ReadDeviceInfo, ErrorKind::NotSupportedTag));

        let result = controller.send(ReadDeviceInfo).await;

        assert!(matches!(
            result,
            Err(Error::DeviceError {
                device: 0,
                kind: crate::ErrorKind::Unsupported,
                ..
            })
        ));
    }

    #[tokio::test(start_paused = true)]
    async fn pre_encoded_frames_send_the_same_rounds_as_the_command() {
        let (controller, chain) = open_chain(2).await;
        chain.borrow_mut().sent.clear();
        controller.send(crate::commands::Clear).await.unwrap();
        let direct: Vec<Tag> = chain
            .borrow_mut()
            .sent
            .drain(..)
            .map(|(tag, _)| tag)
            .collect();

        let frames = Frames::encode(controller.geometry(), crate::commands::Clear).unwrap();
        controller.send(&frames).await.unwrap();
        let encoded: Vec<Tag> = chain.borrow().sent.iter().map(|&(tag, _)| tag).collect();

        assert!(!direct.is_empty());
        assert_eq!(encoded, direct);
    }

    #[tokio::test(start_paused = true)]
    async fn a_command_longer_than_the_window_goes_out_while_its_reply_is_held() {
        let (controller, _) = open_chain(2).await;

        let reply = controller
            .submit(std::vec![crate::commands::SetSilencer::default(); 64])
            .await
            .unwrap();

        reply.await.unwrap();
    }
}
