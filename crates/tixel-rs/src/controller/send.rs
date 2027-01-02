use tixel_firmware_protocol::array::{ArrayInstruction, NUM_BLOCKS_PER_LANE};
use tixel_firmware_protocol::gateway::instruction::{
    ArrayTransact, BlockReply, GatewayInstruction,
};
use tixel_firmware_protocol::gateway::{LANES, Tag};
use tokio::sync::oneshot;
use zerocopy::FromBytes;

use super::Controller;
use super::connection::{Message, Payload};
use crate::command::Command;
use crate::error::Error;
use crate::transport::parse_frame;

impl Controller {
    pub async fn send<C: Command>(&self, command: C) -> Result<C::Output, Error> {
        command.run(self).await
    }

    pub(crate) async fn dispatch<I: GatewayInstruction>(
        &self,
        instruction: I,
        device: Option<usize>,
    ) -> Result<Vec<I::Response>, Error> {
        let bytes = instruction.as_bytes().to_vec().into();
        let payload = match device {
            Some(device) => Payload::Unicast(vec![(device, bytes)]),
            None => Payload::Broadcast(bytes),
        };
        self.submit(I::tag(), payload).await?.await
    }

    async fn submit<R: FromBytes>(
        &self,
        tag: Tag,
        payload: Payload,
    ) -> Result<impl Future<Output = Result<Vec<R>, Error>> + use<R>, Error> {
        let (reply, replies) = oneshot::channel();
        self.outbox
            .send(Message {
                tag,
                payload,
                reply,
            })
            .await
            .map_err(|_| Error::ConnectionClosed)?;
        Ok(async move {
            let mut replies = replies.await.map_err(|_| Error::ConnectionClosed)??;
            replies.sort_unstable_by_key(|&(unit, _)| unit);
            replies
                .into_iter()
                .map(|(unit, datagram)| {
                    let (_, response) = parse_frame(&datagram).ok_or(Error::InvalidResponse)?;
                    response.map_err(|e| Error::from_response(unit, e))
                })
                .collect()
        })
    }

    pub async fn array_broadcast<I: ArrayInstruction + Copy>(
        &self,
        instruction: I,
    ) -> Result<Vec<Vec<I::Response>>, Error> {
        block_results(
            self.dispatch(ArrayTransact::broadcast(instruction), None)
                .await?,
        )
    }

    pub(crate) async fn send_frames(&self, frames: Vec<Payload>) -> Result<(), Error> {
        let mut replies = Vec::with_capacity(frames.len());
        for frame in frames {
            replies.push(self.submit(Tag::ArrayTransact, frame).await?);
        }
        for reply in replies {
            block_results::<()>(reply.await?)?;
        }
        Ok(())
    }
}

type BlockReplies<R> = [[BlockReply<R>; NUM_BLOCKS_PER_LANE]; LANES];

fn block_results<R>(devices: Vec<BlockReplies<R>>) -> Result<Vec<Vec<R>>, Error> {
    devices
        .into_iter()
        .enumerate()
        .map(|(device, lanes)| {
            lanes
                .into_iter()
                .flatten()
                .map(|reply| {
                    reply
                        .into_result()
                        .map_err(|kind| Error::device(device, kind))
                })
                .collect()
        })
        .collect()
}

#[derive(Clone, Copy)]
pub struct DeviceController<'c> {
    controller: &'c Controller,
    device: usize,
}

impl DeviceController<'_> {
    pub async fn send<I: GatewayInstruction>(self, instruction: I) -> Result<I::Response, Error> {
        self.controller
            .dispatch(instruction, Some(self.device))
            .await?
            .pop()
            .ok_or(Error::InvalidResponse)
    }
}

impl Controller {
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
}
