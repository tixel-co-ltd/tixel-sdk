use core::net::Ipv6Addr;

use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned};

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned,
)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[repr(transparent)]
pub struct MacAddress([u8; 6]);

impl MacAddress {
    pub const BROADCAST: Self = Self([0xFF; 6]);
    pub const NOT_INITIALIZED: Self = Self([0x00; 6]);

    pub const fn new(bytes: [u8; 6]) -> Self {
        Self(bytes)
    }

    pub const fn bytes(&self) -> &[u8; 6] {
        &self.0
    }

    pub const fn into_array(self) -> [u8; 6] {
        self.0
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned,
)]
#[repr(transparent)]
pub struct Ipv6AddrBytes([u8; 16]);

impl Ipv6AddrBytes {
    pub const fn new(addr: Ipv6Addr) -> Self {
        Self(addr.octets())
    }

    pub const fn octets(&self) -> &[u8; 16] {
        &self.0
    }
}

impl From<Ipv6Addr> for Ipv6AddrBytes {
    fn from(addr: Ipv6Addr) -> Self {
        Self(addr.octets())
    }
}

impl From<Ipv6AddrBytes> for Ipv6Addr {
    fn from(bytes: Ipv6AddrBytes) -> Self {
        Self::from(bytes.0)
    }
}
