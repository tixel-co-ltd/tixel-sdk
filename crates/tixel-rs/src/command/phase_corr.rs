use std::vec::Vec;

use tixel_firmware_protocol::array::{
    TRANSDUCERS_PER_BLOCK,
    instruction::{self},
};
use tixel_rs_core::{
    geometry::{Geometry, Tixel},
    value::Phase,
};

use super::Command;
use super::payload::{broadcast, check_shape, impl_command, lanes, per_device};
use crate::Error;
use crate::controller::{Controller, Payload};
use crate::error::PayloadError;

#[derive(Clone, Copy, Debug)]
pub struct WritePhaseCorrection<'a> {
    pub phases: &'a [Vec<Phase>],
}

impl WritePhaseCorrection<'_> {
    fn frames(&self, geometry: &Geometry) -> Result<Vec<Payload>, PayloadError> {
        check_shape(self.phases, geometry)?;
        Ok(vec![per_device(geometry, |device| {
            lanes(|transducer| self.phases[device][transducer].0)
                .map(instruction::WritePhaseCorrection)
        })])
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ReadPhaseCorrection;

impl Command for ReadPhaseCorrection {
    type Output = Vec<Vec<Phase>>;

    async fn run(self, c: &Controller) -> Result<Self::Output, Error> {
        let devices = c.array_broadcast(instruction::ReadPhaseCorrection).await?;
        Ok(devices
            .iter()
            .map(|blocks| {
                (0..Tixel::NUM_TRANSDUCERS)
                    .map(|transducer| {
                        let wire = Tixel::wire_index(transducer);
                        Phase(blocks[wire / TRANSDUCERS_PER_BLOCK][wire % TRANSDUCERS_PER_BLOCK])
                    })
                    .collect()
            })
            .collect())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct StorePhaseCorrection;

impl Command for StorePhaseCorrection {
    type Output = ();

    async fn run(self, c: &Controller) -> Result<(), Error> {
        let stored = c.array_broadcast(instruction::StorePhaseCorrection).await;
        c.synchronize().await?;
        stored.map(|_| ())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RestorePhaseCorrection;

impl RestorePhaseCorrection {
    fn frames(&self, _geometry: &Geometry) -> Result<Vec<Payload>, PayloadError> {
        Ok(vec![broadcast(instruction::RestorePhaseCorrection)])
    }
}

impl_command!(WritePhaseCorrection<'_>, RestorePhaseCorrection,);
