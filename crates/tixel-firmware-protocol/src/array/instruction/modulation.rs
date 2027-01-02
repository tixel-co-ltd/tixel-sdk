use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned, little_endian::U16};

use crate::{
    array::{ArrayInstruction, ArrayTag},
    value::{Bank, LoopBehavior},
};

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[repr(C)]
pub struct ConfigModulation {
    pub bank: u8,
    _reserved: u8,
    pub divider: U16,
    pub size: U16,
    pub rep: U16,
}

impl ConfigModulation {
    pub fn new(bank: Bank, divider: u16, size: usize, loop_behavior: LoopBehavior) -> Self {
        Self {
            bank: bank as u8,
            _reserved: 0,
            divider: divider.into(),
            size: (size as u16).into(),
            rep: loop_behavior.to_wire().into(),
        }
    }
}

impl ArrayInstruction for ConfigModulation {
    const TAG: ArrayTag = ArrayTag::ConfigModulation;
    type Response = ();
}

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[repr(C)]
pub struct ChangeModulationBank {
    pub bank: u8,
    pub transition_mode: u8,
}

impl ArrayInstruction for ChangeModulationBank {
    const TAG: ArrayTag = ArrayTag::ChangeModulationBank;
    type Response = ();
}

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[repr(C)]
pub struct WriteModulationBuf {
    pub offset: U16,
    pub len: U16,
    data: [u8; Self::MAX_CHUNK_SIZE],
}

impl WriteModulationBuf {
    pub const MAX_CHUNK_SIZE: usize = 140;

    pub fn new(offset: u16, chunk: &[u8]) -> Self {
        let mut data = [0; Self::MAX_CHUNK_SIZE];
        data[..chunk.len()].copy_from_slice(chunk);
        Self {
            offset: offset.into(),
            len: (chunk.len() as u16).into(),
            data,
        }
    }

    pub fn data(&self) -> Option<&[u8]> {
        self.data.get(..self.len.get() as usize)
    }
}

impl ArrayInstruction for WriteModulationBuf {
    const TAG: ArrayTag = ArrayTag::WriteModulationBuf;
    type Response = ();
}
