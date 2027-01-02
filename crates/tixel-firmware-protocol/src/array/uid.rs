use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout};

#[derive(Clone, Copy, PartialEq, Eq, Default, FromBytes, IntoBytes, Immutable, KnownLayout)]
#[cfg_attr(any(feature = "impl-debug", test), derive(Debug))]
pub struct Uid(pub [u8; 8]);
