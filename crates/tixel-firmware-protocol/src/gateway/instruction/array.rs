use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned, little_endian::U16};

use super::GatewayInstruction;
use crate::{
    ErrorKind,
    array::{ArrayInstruction, NUM_BLOCKS_PER_LANE},
    gateway::{LANES, MAX_PAYLOAD_SIZE, Tag},
};

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[repr(C)]
pub struct ArrayTransactHeader {
    pub tag: u8,
    pub reply_size: u8,
    pub timeout_ms: U16,
}

#[derive(Debug, Clone, Copy, IntoBytes, Immutable, Unaligned)]
#[repr(C)]
pub struct ArrayTransact<C> {
    header: ArrayTransactHeader,
    lanes: [C; LANES],
}

impl<C: ArrayInstruction> ArrayTransact<C> {
    pub fn new(lanes: [C; LANES]) -> Self {
        const { assert!(size_of::<<Self as GatewayInstruction>::Response>() <= MAX_PAYLOAD_SIZE) };
        Self {
            header: ArrayTransactHeader {
                tag: C::TAG as u8,
                reply_size: size_of::<BlockReply<C::Response>>() as u8,
                timeout_ms: C::TIMEOUT_MS.into(),
            },
            lanes,
        }
    }

    pub fn broadcast(command: C) -> Self
    where
        C: Copy,
    {
        Self::new([command; LANES])
    }
}

impl<C: ArrayInstruction> GatewayInstruction for ArrayTransact<C> {
    type Response = [[BlockReply<C::Response>; NUM_BLOCKS_PER_LANE]; LANES];

    fn tag() -> Tag {
        Tag::ArrayTransact
    }
}

#[derive(Debug, Clone, Copy, FromBytes)]
#[repr(C)]
pub struct BlockReply<R> {
    error: u8,
    _reserved: [u8; 3],
    data: R,
}

impl<R> BlockReply<R> {
    pub fn result(&self) -> Result<&R, ErrorKind> {
        match ErrorKind::from(self.error) {
            ErrorKind::NoError => Ok(&self.data),
            kind => Err(kind),
        }
    }

    pub fn into_result(self) -> Result<R, ErrorKind> {
        match ErrorKind::from(self.error) {
            ErrorKind::NoError => Ok(self.data),
            kind => Err(kind),
        }
    }
}

#[derive(Debug, Clone, Copy, IntoBytes, Immutable)]
#[repr(C)]
pub struct GatewayResetArray;

impl GatewayInstruction for GatewayResetArray {
    type Response = ();

    fn tag() -> Tag {
        Tag::GatewayResetArray
    }
}
