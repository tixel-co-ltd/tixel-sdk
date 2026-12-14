#![cfg_attr(not(test), no_std)]

extern crate alloc;
#[cfg(feature = "std")]
extern crate std;

#[cfg(feature = "std")]
mod client;
pub mod commands;
mod controller;
mod datagram;
mod device_info;
pub mod error;
#[doc(hidden)]
pub mod instruction;
mod lock;
#[cfg(test)]
mod test_support;
mod transport;
pub mod udp;

#[doc(hidden)]
pub use tixel_rs_core::protocol;
pub use tixel_rs_core::{common, geometry, nalgebra, params, units, value};

#[cfg(feature = "std")]
pub use client::Client;
#[doc(hidden)]
pub use controller::UnitEntry;
pub use controller::{Controller, DeviceStats, InflightFrames, InitError, Response};
pub use datagram::{Datagram, Frame, FrameIter, Frames};
pub use device_info::{DeviceInfo, SerialNumber};
pub use error::{Error, ErrorKind, PayloadError, SilencerAxis};
pub use instruction::FirmwareConfig;
pub use tixel_rs_core::{
    Angle, Device, FirmwareVersion, Freq, Geometry, Length, Point3, Quaternion, Tixel,
    TransducerMask, TransducerMaskError, UnitQuaternion, UnitVector3, Vector3, Velocity, offset,
    point,
};
pub use transport::{Transport, TransportError};
#[cfg(feature = "std")]
pub use udp::TokioUdpTransport;
pub use udp::{Interface, TransportOption, UdpError};
