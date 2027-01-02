use std::num::NonZeroU16;
use std::vec::Vec;

use tixel_firmware_protocol::array::instruction::{self, SilencerMode};
use tixel_rs_core::geometry::Geometry;

use super::payload::{broadcast, impl_command};
use crate::controller::Payload;
use crate::error::PayloadError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfigSilencer {
    Disabled,
    UpdateRate {
        phase: NonZeroU16,
        intensity: NonZeroU16,
    },
    CompletionSteps {
        phase: NonZeroU16,
        intensity: NonZeroU16,
    },
}

impl ConfigSilencer {
    fn frames(&self, _geometry: &Geometry) -> Result<Vec<Payload>, PayloadError> {
        let (mode, phase, intensity) = match *self {
            Self::Disabled => (SilencerMode::Disabled, 0, 0),
            Self::UpdateRate { phase, intensity } => {
                (SilencerMode::UpdateRate, phase.get(), intensity.get())
            }
            Self::CompletionSteps { phase, intensity } => {
                (SilencerMode::CompletionSteps, phase.get(), intensity.get())
            }
        };
        Ok(vec![broadcast(instruction::ConfigSilencer::new(
            mode, phase, intensity,
        ))])
    }
}

impl_command!(ConfigSilencer);
