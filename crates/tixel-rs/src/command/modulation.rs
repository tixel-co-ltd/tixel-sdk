use std::vec::Vec;

use tixel_firmware_protocol::{
    array::{
        MOD_BUF_SIZE,
        instruction::{self},
    },
    value::Bank,
};
use tixel_rs_core::{
    geometry::Geometry,
    value::{LoopBehavior, SamplingConfig, TransitionMode},
};

use super::Command;
use super::payload::{broadcast, check_samples, impl_command};
use crate::Error;
use crate::controller::{Controller, Payload};
use crate::error::PayloadError;

#[derive(Clone, Copy, Debug)]
pub struct Modulation<'a> {
    pub bank: Bank,
    pub config: SamplingConfig,
    pub data: &'a [u8],
    pub loop_behavior: LoopBehavior,
    pub transition_mode: TransitionMode,
}

impl<'a> Modulation<'a> {
    #[must_use]
    pub const fn new(config: SamplingConfig, data: &'a [u8]) -> Self {
        Self {
            bank: Bank::B0,
            config,
            data,
            loop_behavior: LoopBehavior::Infinite,
            transition_mode: TransitionMode::Immediate,
        }
    }
}

impl Command for Modulation<'_> {
    type Output = ();

    async fn run(self, c: &Controller) -> Result<(), Error> {
        let bank = self.bank;
        c.send(WriteModulationBuf {
            bank,
            offset: 0,
            data: self.data,
        })
        .await?;
        c.send(ConfigModulation {
            bank,
            config: self.config,
            size: self.data.len(),
            loop_behavior: self.loop_behavior,
        })
        .await?;
        c.send(ChangeModulationBank {
            bank,
            transition_mode: self.transition_mode,
        })
        .await
    }
}

#[derive(Clone, Copy, Debug)]
pub struct WriteModulationBuf<'a> {
    pub bank: Bank,
    pub offset: usize,
    pub data: &'a [u8],
}

impl WriteModulationBuf<'_> {
    fn frames(&self, _geometry: &Geometry) -> Result<Vec<Payload>, PayloadError> {
        check_samples(self.offset, self.data.len(), MOD_BUF_SIZE)?;
        let base = self.bank as usize * MOD_BUF_SIZE + self.offset;
        let chunk_size = instruction::WriteModulationBuf::MAX_CHUNK_SIZE;
        Ok(self
            .data
            .chunks(chunk_size)
            .enumerate()
            .map(|(i, chunk)| {
                let offset = (base + i * chunk_size) as u16;
                broadcast(instruction::WriteModulationBuf::new(offset, chunk))
            })
            .collect())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ConfigModulation {
    pub bank: Bank,
    pub config: SamplingConfig,
    pub size: usize,
    pub loop_behavior: LoopBehavior,
}

impl ConfigModulation {
    fn frames(&self, _geometry: &Geometry) -> Result<Vec<Payload>, PayloadError> {
        check_samples(0, self.size, MOD_BUF_SIZE)?;
        Ok(vec![broadcast(instruction::ConfigModulation::new(
            self.bank,
            self.config.divide().get(),
            self.size,
            self.loop_behavior,
        ))])
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ChangeModulationBank {
    pub bank: Bank,
    pub transition_mode: TransitionMode,
}

impl ChangeModulationBank {
    fn frames(&self, _geometry: &Geometry) -> Result<Vec<Payload>, PayloadError> {
        Ok(vec![broadcast(instruction::ChangeModulationBank {
            bank: self.bank as _,
            transition_mode: self.transition_mode.to_wire(),
        })])
    }
}

impl_command!(
    WriteModulationBuf<'_>,
    ConfigModulation,
    ChangeModulationBank
);
