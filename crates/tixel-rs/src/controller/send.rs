use alloc::collections::VecDeque;
use alloc::vec::Vec;
use core::future::Future;

use tixel_rs_core::protocol::Tag;

use super::inflight::Collected;
use super::round::Payloads;
use super::{Controller, frame_tag};
use crate::commands::{Decode, Distribution, Request, ToAll, ToOne};
use crate::datagram::{Frame, FrameKind, Frames};
use crate::error::{Error, convert_hal};
use crate::instruction::{RxFrame, check_response_error};
use crate::transport::Transport;

#[derive(Clone, Copy)]
pub struct DeviceController<'c, T: Transport> {
    controller: &'c Controller<T>,
    device: usize,
}

impl<T: Transport> Controller<T> {
    pub async fn send<R: Request + ToAll>(&self, request: R) -> Result<R::Output, Error> {
        self.submit(request).await?.await
    }

    pub async fn submit<R: Request + ToAll>(
        &self,
        request: R,
    ) -> Result<impl Future<Output = Result<R::Output, Error>>, Error> {
        let (inflight, mut decoder) = self.dispatch(request, None).await?;
        Ok(async move {
            let mut devices: Vec<Vec<RxFrame>> =
                (0..self.units.len()).map(|_| Vec::new()).collect();
            for replies in inflight.finish().await? {
                for (unit, frame) in replies {
                    devices[unit].push(frame);
                }
            }
            let replies = devices
                .into_iter()
                .enumerate()
                .map(|(device, frames)| decoder.decode(device, frames))
                .collect::<Result<Vec<_>, Error>>()?;
            Ok(R::gather(replies))
        })
    }

    #[must_use]
    pub fn device(&self, device: usize) -> DeviceController<'_, T> {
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
    ) -> Result<(Inflight<'_, T>, impl Decode<Reply = R::Reply>), Error> {
        let (frames, decoder) = Frames::encode_request(&self.geometry, request)?;
        let mut inflight = Inflight {
            controller: self,
            pending: VecDeque::with_capacity(frames.len()),
            replies: Vec::with_capacity(frames.len()),
        };
        for frame in &frames {
            if frame.kind() == FrameKind::Fenced {
                inflight.settle().await?;
            }
            let msg_id = self.transmit_frame(frame, device).await?;
            inflight.pending.push_back(msg_id);
            inflight.harvest();
        }
        Ok((inflight, decoder))
    }

    async fn transmit_frame(&self, frame: Frame<'_>, device: Option<usize>) -> Result<u16, Error> {
        if frame.kind() == FrameKind::Synchronize {
            self.synchronize().await?;
            return self.start_round(Tag::Echo, Payloads::Broadcast(&[])).await;
        }
        if let Some(device) = device {
            let datagram = frame.datagram_for(device);
            return self
                .start_round(datagram.tag, Payloads::Unit(device, datagram.payload()))
                .await;
        }
        let payloads = match frame.distribution() {
            Distribution::Broadcast => Payloads::Broadcast(frame.datagrams()[0].payload()),
            Distribution::PerDevice => Payloads::PerUnit(frame.datagrams()),
        };
        self.start_round(frame_tag(frame), payloads).await
    }
}

impl<'c, T: Transport> DeviceController<'c, T> {
    pub async fn send<R: Request + ToOne>(self, request: R) -> Result<R::Reply, Error> {
        self.submit(request).await?.await
    }

    pub async fn submit<R: Request + ToOne>(
        self,
        request: R,
    ) -> Result<impl Future<Output = Result<R::Reply, Error>> + use<'c, R, T>, Error> {
        let (inflight, mut decoder) = self.controller.dispatch(request, Some(self.device)).await?;
        Ok(async move {
            let frames = inflight
                .finish()
                .await?
                .into_iter()
                .flatten()
                .map(|(_, frame)| frame)
                .collect();
            decoder.decode(self.device, frames)
        })
    }
}

struct Inflight<'c, T: Transport> {
    controller: &'c Controller<T>,
    pending: VecDeque<u16>,
    replies: Vec<Vec<(usize, RxFrame)>>,
}

impl<T: Transport> Inflight<'_, T> {
    async fn settle(&mut self) -> Result<(), Error> {
        while let Some(&msg_id) = self.pending.front() {
            let replies = self.controller.collect_round(msg_id).await?;
            self.pending.pop_front();
            self.replies.push(replies);
        }
        for (unit, frame) in self.replies.iter().flatten() {
            check_response_error(frame).map_err(|e| convert_hal(*unit, e))?;
        }
        Ok(())
    }

    fn harvest(&mut self) {
        let mut rounds = self.controller.rounds.lock();
        while let Some(&msg_id) = self.pending.front() {
            let Collected::Done(replies) = rounds.take(msg_id) else {
                break;
            };
            self.pending.pop_front();
            self.replies.push(replies);
        }
    }

    async fn finish(mut self) -> Result<Vec<Vec<(usize, RxFrame)>>, Error> {
        self.controller.drain()?;
        {
            let mut rounds = self.controller.rounds.lock();
            for &msg_id in &self.pending {
                rounds.hold(msg_id);
            }
        }
        while let Some(&msg_id) = self.pending.front() {
            let replies = self.controller.collect_round(msg_id).await?;
            self.pending.pop_front();
            self.replies.push(replies);
        }
        Ok(core::mem::take(&mut self.replies))
    }
}

impl<T: Transport> Drop for Inflight<'_, T> {
    fn drop(&mut self) {
        for &msg_id in &self.pending {
            self.controller.release(msg_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use bytes::Bytes;
    use tixel_rs_core::protocol::{ARRAY_PIPELINE_WINDOW, ErrorKind};

    use crate::commands::ReadDeviceInfo;
    use crate::instruction::Echo;
    use crate::test_support::open_chain;

    use super::*;

    #[tokio::test]
    async fn a_device_send_reaches_only_that_unit() {
        let (controller, _) = open_chain(3).await;

        let echoed = controller
            .device(2)
            .send(Echo::new(Bytes::from_static(&[9])))
            .await
            .unwrap();

        assert_eq!(echoed, Bytes::from_static(&[9]));
        let acked: Vec<u64> = controller.stats().iter().map(|s| s.acked).collect();
        assert_eq!(acked, vec![0, 0, 1]);
    }

    #[tokio::test]
    async fn a_gateway_error_stops_device_info_before_the_array_read() {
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
        assert!(
            !chain
                .borrow()
                .sent
                .iter()
                .any(|&(tag, _)| tag == Tag::ArrayReadDeviceInfo)
        );
    }

    #[tokio::test]
    async fn a_dropped_reply_future_leaves_no_round_behind() {
        let (controller, _) = open_chain(2).await;

        drop(controller.submit(Echo::new(Bytes::new())).await.unwrap());

        controller.drain().unwrap();
        assert_eq!(controller.rounds.lock().next_expiry(), None);
        assert!(controller.rounds.lock().has_room(true));
    }

    #[tokio::test]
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

    #[tokio::test]
    async fn a_held_reply_keeps_only_unanswered_rounds_in_the_table() {
        let (controller, _) = open_chain(2).await;

        let reply = controller
            .submit(alloc::vec![crate::commands::SetSilencer::default(); 64])
            .await
            .unwrap();

        assert!(controller.rounds.lock().len() <= ARRAY_PIPELINE_WINDOW);
        reply.await.unwrap();
        assert_eq!(controller.rounds.lock().len(), 0);
    }
}
