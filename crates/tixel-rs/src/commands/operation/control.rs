use bytes::BytesMut;
use tixel_rs_core::geometry::{Device, Tixel};
use tixel_rs_core::protocol::Tag;

use super::{ConfigFociTransducers, Operation, sealed};
use crate::commands::{CheckAll, Command, Decode, Request, ToAll};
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

struct ClearArray;

impl sealed::Sealed for ClearArray {}

impl Operation for ClearArray {
    fn tag(&self) -> Tag {
        Tag::ArrayClear
    }

    fn encode(&self, _device: &Device, _out: &mut BytesMut) -> Result<(), Error> {
        Ok(())
    }
}

impl Command for Clear {
    fn expand(self, expansion: &mut Expansion<'_>) -> Result<(), Error> {
        expansion.push_op(&ClearArray)?;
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

impl Request for Synchronize {
    type Output = ();
    type Reply = ();

    fn expand(
        self,
        expansion: &mut Expansion<'_>,
    ) -> Result<impl Decode<Reply = Self::Reply> + use<>, Error> {
        expansion.push_synchronize();
        Ok(CheckAll)
    }

    fn gather(_: alloc::vec::Vec<()>) {}
}

impl ToAll for Synchronize {}

impl Command for ConfigureFociGeometry {
    fn expand(self, expansion: &mut Expansion<'_>) -> Result<(), Error> {
        for block_id in 1..=Tixel::BLOCKS_PER_LANE {
            expansion.push_op(&ConfigFociTransducers {
                block_id: block_id as u8,
            })?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use tixel_rs_core::protocol::Tag;

    use crate::commands::{ConfigureFociGeometry, Distribution};
    use crate::test_support::geometry;
    use crate::{Frames, Tixel};

    #[test]
    fn configure_foci_geometry_addresses_every_array_module() {
        let frames = Frames::encode(&geometry(2), ConfigureFociGeometry).unwrap();
        assert_eq!(frames.len(), Tixel::BLOCKS_PER_LANE);
        for (idx, frame) in frames.iter().enumerate() {
            assert_eq!(frame.datagrams()[0].tag, Tag::ArrayConfigFociTransducers);
            assert_eq!(frame.distribution(), Distribution::PerDevice);
            assert_eq!(frame.datagrams().len(), 2);
            assert_eq!(frame.datagrams()[0].payload()[0], idx as u8 + 1);
        }
    }
}
