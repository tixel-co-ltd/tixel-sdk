//! Wire protocol definitions shared by the Tixel client library and the Gateway / Array firmware.
//!
//! Everything that appears on the wire between the PC, the Gateway and an Array Module is defined
//! here exactly once: tags, error codes, the Tixel header and the payload of every command.
//! `specs/ethernet-protocol.md` and `specs/uart-protocol.md` are the normative description of
//! these layouts; this crate is their Rust encoding.
//!
//! The crate is `no_std` and allocation free so that the firmware can use the same types as the
//! client. Transport framing lives outside: Ethernet/IPv6/UDP in `tixel-gateway-protocol`,
//! COBS/CRC over UART in `tixel-array-protocol`.

#![cfg_attr(not(test), no_std)]

mod address;
pub mod command;
mod error_kind;
mod firmware_version;
mod header;
mod lane;
pub mod params;
mod tag;
pub mod value;

pub use address::{Address, Ipv6AddrBytes};
pub use command::*;
pub use error_kind::{ErrorKind, ErrorSource};
pub use firmware_version::FirmwareVersion;
pub use header::{TixelFrame, TixelHeader};
pub use lane::{DeviceBlock, LaneBlock, LaneMap};
pub use params::*;
pub use tag::Tag;
pub use value::{
    Emission, Freq, Intensity, LoopBehavior, ModulationBank, PatternBank, Phase, SamplingConfig,
    SamplingConfigError, TRANSITION_MODE_EXT, TRANSITION_MODE_IMMEDIATE, TRANSITION_MODE_SYNC_IDX,
    TransitionMode, ULTRASOUND_PERIOD,
};
