use bytes::BytesMut;
use tixel_rs_core::geometry::{Device, Tixel};
use tixel_rs_core::protocol::Tag;

use super::{ConfigFociTransducers, Operation, sealed};
use crate::commands::Command;
use crate::datagram::Expansion;
use crate::error::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clear;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReleaseFailsafe;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConfigureFociGeometry;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Synchronize;

struct ArrayClear;

impl sealed::Sealed for ArrayClear {}

impl Operation for ArrayClear {
    fn tag(&self) -> Tag {
        Tag::ArrayClear
    }

    fn encode(&self, _device: &Device, _out: &mut BytesMut) -> Result<(), Error> {
        Ok(())
    }
}

impl Command for Clear {
    fn expand(self, expansion: &mut Expansion<'_>) -> Result<(), Error> {
        expansion.push_op(&ArrayClear)?;
        expansion.push(ConfigureFociGeometry)?;
        Ok(())
    }
}

impl sealed::Sealed for ReleaseFailsafe {}

impl Operation for ReleaseFailsafe {
    fn tag(&self) -> Tag {
        Tag::ReleaseFailsafe
    }

    fn encode(&self, _device: &Device, _out: &mut BytesMut) -> Result<(), Error> {
        Ok(())
    }
}

impl sealed::Sealed for Synchronize {}

impl Operation for Synchronize {
    fn tag(&self) -> Tag {
        Tag::ArrayRealign
    }

    fn encode(&self, _device: &Device, _out: &mut BytesMut) -> Result<(), Error> {
        Ok(())
    }
}

impl Command for ConfigureFociGeometry {
    fn expand(self, expansion: &mut Expansion<'_>) -> Result<(), Error> {
        for device_id in 1..=Tixel::DEVICES_PER_LANE {
            expansion.push_op(&ConfigFociTransducers {
                device_id: device_id as u8,
            })?;
        }
        Ok(())
    }
}
