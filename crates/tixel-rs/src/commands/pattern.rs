use alloc::vec::Vec;
use tixel_rs_core::value::{Emission, PatternBank, TransitionMode};

use super::Command;
use super::operation::{ActivatePatternBank, HoldPattern, WritePatternFused, WritePatternPacked};
use crate::datagram::Expansion;
use crate::error::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PatternEncoding {
    #[default]
    Full,
    Packed62,
}

#[derive(Clone, Copy, Debug)]
pub struct Pattern<'a> {
    pub bank: PatternBank,
    pub emissions: &'a [Vec<Emission>],
    pub transition_mode: TransitionMode,
    pub encoding: PatternEncoding,
}

impl<'a> Pattern<'a> {
    #[must_use]
    pub fn new(emissions: &'a [Vec<Emission>]) -> Self {
        Self::with_bank(PatternBank::B0, emissions)
    }

    #[must_use]
    pub fn with_bank(bank: PatternBank, emissions: &'a [Vec<Emission>]) -> Self {
        Self {
            bank,
            emissions,
            transition_mode: TransitionMode::Immediate,
            encoding: PatternEncoding::Full,
        }
    }
}

impl Command for Pattern<'_> {
    fn expand(self, expansion: &mut Expansion<'_>) -> Result<(), Error> {
        let bank = self.bank;
        match self.encoding {
            PatternEncoding::Full => {
                expansion.push_op(&WritePatternFused {
                    bank,
                    transition_mode: self.transition_mode,
                    emissions: self.emissions,
                })?;
            }
            PatternEncoding::Packed62 => {
                expansion.push_op(&WritePatternPacked {
                    bank,
                    index: 0,
                    emissions: self.emissions,
                })?;
                expansion.push_op(&HoldPattern { bank })?;
                expansion.push_op(&ActivatePatternBank {
                    bank,
                    transition_mode: self.transition_mode,
                })?;
            }
        }
        Ok(())
    }
}
