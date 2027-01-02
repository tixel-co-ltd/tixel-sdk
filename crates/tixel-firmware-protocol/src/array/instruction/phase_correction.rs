use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned};

use crate::array::{ArrayInstruction, ArrayTag, NUM_BLOCKS_PER_LANE, TRANSDUCERS_PER_BLOCK};

const STORE_TIMEOUT_MS: u16 = 3000;

#[derive(Debug, Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[repr(transparent)]
pub struct WritePhaseCorrection(pub [[u8; TRANSDUCERS_PER_BLOCK]; NUM_BLOCKS_PER_LANE]);

impl ArrayInstruction for WritePhaseCorrection {
    const TAG: ArrayTag = ArrayTag::WritePhaseCorrection;
    type Response = ();
}

#[derive(Debug, Clone, Copy, IntoBytes, Immutable, Unaligned)]
#[repr(C)]
pub struct StorePhaseCorrection;

impl ArrayInstruction for StorePhaseCorrection {
    const TAG: ArrayTag = ArrayTag::StorePhaseCorrection;
    const TIMEOUT_MS: u16 = STORE_TIMEOUT_MS;
    type Response = ();
}

#[derive(Debug, Clone, Copy, IntoBytes, Immutable, Unaligned)]
#[repr(C)]
pub struct RestorePhaseCorrection;

impl ArrayInstruction for RestorePhaseCorrection {
    const TAG: ArrayTag = ArrayTag::RestorePhaseCorrection;
    type Response = ();
}

#[derive(Debug, Clone, Copy, IntoBytes, Immutable, Unaligned)]
#[repr(C)]
pub struct ReadPhaseCorrection;

impl ArrayInstruction for ReadPhaseCorrection {
    const TAG: ArrayTag = ArrayTag::ReadPhaseCorrection;
    type Response = [u8; TRANSDUCERS_PER_BLOCK];
}
