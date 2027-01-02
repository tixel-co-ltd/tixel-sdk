use std::vec::Vec;

use tixel_firmware_protocol::{
    array::{ArrayInstruction, NUM_BLOCKS_PER_LANE, TRANSDUCERS_PER_BLOCK},
    gateway::{LANES, instruction::ArrayTransact},
};
use tixel_rs_core::geometry::{Geometry, Tixel};
use zerocopy::IntoBytes;

use crate::controller::Payload;
use crate::error::PayloadError;

pub(super) type Lane<T> = [[T; TRANSDUCERS_PER_BLOCK]; NUM_BLOCKS_PER_LANE];

pub(super) fn lanes<T>(value: impl Fn(usize) -> T) -> [Lane<T>; LANES] {
    std::array::from_fn(|lane| {
        std::array::from_fn(|block| {
            std::array::from_fn(|transducer| {
                let block = lane * NUM_BLOCKS_PER_LANE + block;
                value(Tixel::grid_index(
                    block * TRANSDUCERS_PER_BLOCK + transducer,
                ))
            })
        })
    })
}

pub(super) fn broadcast<I: ArrayInstruction<Response = ()> + Copy>(instruction: I) -> Payload {
    Payload::Broadcast(
        ArrayTransact::broadcast(instruction)
            .as_bytes()
            .to_vec()
            .into(),
    )
}

pub(super) fn per_device<I: ArrayInstruction<Response = ()>>(
    geometry: &Geometry,
    instruction: impl Fn(usize) -> [I; LANES],
) -> Payload {
    Payload::Unicast(
        (0..geometry.num_devices())
            .map(|device| {
                let transact = ArrayTransact::new(instruction(device));
                (device, transact.as_bytes().to_vec().into())
            })
            .collect(),
    )
}

pub(super) fn check_shape<T>(data: &[Vec<T>], geometry: &Geometry) -> Result<(), PayloadError> {
    if data.len() != geometry.num_devices() {
        return Err(PayloadError::DeviceCountMismatch {
            expected: geometry.num_devices(),
            got: data.len(),
        });
    }
    for (row, device) in data.iter().zip(geometry) {
        if row.len() != device.num_transducers() {
            return Err(PayloadError::TransducerCountMismatch {
                device: device.idx(),
                expected: device.num_transducers(),
                got: row.len(),
            });
        }
    }
    Ok(())
}

pub(super) fn check_samples(offset: usize, len: usize, max: usize) -> Result<(), PayloadError> {
    if len == 0 || offset.checked_add(len).is_none_or(|end| end > max) {
        return Err(PayloadError::SamplesOutOfRange { offset, len, max });
    }
    Ok(())
}

macro_rules! impl_command {
    ($($ty:ty),+ $(,)?) => {$(
        impl $crate::command::Command for $ty {
            type Output = ();

            async fn run(
                self,
                c: &$crate::controller::Controller,
            ) -> Result<(), $crate::Error> {
                let frames = self.frames(c.geometry())?;
                c.send_frames(frames).await
            }
        }
    )+};
}
pub(super) use impl_command;
