use zerocopy::{
    FromBytes, Immutable, IntoBytes, KnownLayout, TryFromBytes, Unaligned, little_endian::U16,
};

use crate::{
    array::{ArrayInstruction, ArrayTag, NUM_BLOCKS_PER_LANE, TRANSDUCERS_PER_BLOCK},
    value::{Bank, Drive, LoopBehavior},
};

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[repr(C)]
pub struct ConfigPattern {
    pub bank: u8,
    _reserved: u8,
    pub divider: U16,
    pub size: U16,
    pub rep: U16,
}

impl ConfigPattern {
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

impl ArrayInstruction for ConfigPattern {
    const TAG: ArrayTag = ArrayTag::ConfigPattern;
    type Response = ();
}

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[repr(C)]
pub struct WritePatternPhase {
    pub bank: u8,
    _reserved: u8,
    pub index: U16,
    pub data: [[u8; TRANSDUCERS_PER_BLOCK]; NUM_BLOCKS_PER_LANE],
}

impl WritePatternPhase {
    pub fn new(
        bank: u8,
        index: usize,
        data: [[u8; TRANSDUCERS_PER_BLOCK]; NUM_BLOCKS_PER_LANE],
    ) -> Self {
        Self {
            bank,
            _reserved: 0,
            index: (index as u16).into(),
            data,
        }
    }
}

impl ArrayInstruction for WritePatternPhase {
    const TAG: ArrayTag = ArrayTag::WritePatternPhase;
    type Response = ();
}

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[repr(C)]
pub struct ChangePatternBank {
    pub bank: u8,
    pub transition_mode: u8,
}

impl ArrayInstruction for ChangePatternBank {
    const TAG: ArrayTag = ArrayTag::ChangePatternBank;
    type Response = ();
}

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[repr(C)]
pub struct WritePatternIntensity {
    pub bank: u8,
    _reserved: u8,
    pub index: U16,
    pub data: [[u8; TRANSDUCERS_PER_BLOCK]; NUM_BLOCKS_PER_LANE],
}

impl WritePatternIntensity {
    pub fn new(
        bank: u8,
        index: usize,
        data: [[u8; TRANSDUCERS_PER_BLOCK]; NUM_BLOCKS_PER_LANE],
    ) -> Self {
        Self {
            bank,
            _reserved: 0,
            index: (index as u16).into(),
            data,
        }
    }
}

impl ArrayInstruction for WritePatternIntensity {
    const TAG: ArrayTag = ArrayTag::WritePatternIntensity;
    type Response = ();
}

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[repr(C)]
pub struct WritePatternPacked {
    pub bank: u8,
    _reserved: u8,
    pub index: U16,
    pub data: [[u8; TRANSDUCERS_PER_BLOCK]; NUM_BLOCKS_PER_LANE],
}

impl WritePatternPacked {
    pub fn new(
        bank: u8,
        index: usize,
        data: [[u8; TRANSDUCERS_PER_BLOCK]; NUM_BLOCKS_PER_LANE],
    ) -> Self {
        Self {
            bank,
            _reserved: 0,
            index: (index as u16).into(),
            data,
        }
    }
}

impl ArrayInstruction for WritePatternPacked {
    const TAG: ArrayTag = ArrayTag::WritePatternPacked;
    type Response = ();
}

#[derive(Clone, Copy, TryFromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[repr(C)]
pub struct WritePatternFused {
    pub bank: u8,
    pub transition_mode: u8,
    pub data: [[Drive; TRANSDUCERS_PER_BLOCK]; NUM_BLOCKS_PER_LANE],
}

impl ArrayInstruction for WritePatternFused {
    const TAG: ArrayTag = ArrayTag::WritePatternFused;
    type Response = ();
}
