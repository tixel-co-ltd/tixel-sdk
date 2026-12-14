//! Wire types of the PC ↔ Gateway protocol.
//!
//! The definitions live in [`tixel_protocol`], which the Gateway and Array firmware share with
//! this crate; this module only re-exports what a client needs.

pub use tixel_protocol::{
    ALL_NODES, ARRAY_PIPELINE_WINDOW, Address, ErrorKind, ErrorSource, FirmwareVersion,
    MAX_PAYLOAD_SIZE, TIXEL_UDP_PORT, Tag, TixelFrame, TixelHeader,
};
