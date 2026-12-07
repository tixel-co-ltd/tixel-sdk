use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned, little_endian::U32};

pub const DOWNSTREAM_LINK_FLAG: u8 = 0b01;
pub const DOWNSTREAM_BLOCKED_FLAG: u8 = 0b10;
pub const FAILSAFE_FLAG: u8 = 0b100;

/// `AssignId` carries the unit id the Gateway takes on.
#[repr(C)]
#[derive(Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
pub struct AssignIdRequest {
    pub unit_id: u8,
}

const _: () = assert!(size_of::<AssignIdRequest>() == 1);

/// `GatewayBumpMacSalt` names its target by `unit_id` because the colliding Units share an
/// address and cannot be told apart by a unicast destination.
#[repr(C)]
#[derive(Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
pub struct BumpMacSaltRequest {
    pub unit_id: u8,
}

const _: () = assert!(size_of::<BumpMacSaltRequest>() == 1);

#[repr(C)]
#[derive(Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
pub struct UnitInfoResponse {
    pub unit_id: u8,
    pub flags: u8,
    pub mac_salt: U32,
}

impl UnitInfoResponse {
    pub fn new(
        unit_id: u8,
        downstream_link: bool,
        downstream_blocked: bool,
        failsafe: bool,
        mac_salt: u32,
    ) -> Self {
        let mut flags = 0;
        if downstream_link {
            flags |= DOWNSTREAM_LINK_FLAG;
        }
        if downstream_blocked {
            flags |= DOWNSTREAM_BLOCKED_FLAG;
        }
        if failsafe {
            flags |= FAILSAFE_FLAG;
        }
        Self {
            unit_id,
            flags,
            mac_salt: mac_salt.into(),
        }
    }

    pub const fn downstream_link(&self) -> bool {
        self.flags & DOWNSTREAM_LINK_FLAG != 0
    }

    pub const fn downstream_blocked(&self) -> bool {
        self.flags & DOWNSTREAM_BLOCKED_FLAG != 0
    }

    pub const fn failsafe(&self) -> bool {
        self.flags & FAILSAFE_FLAG != 0
    }
}

/// `UnblockDownstream` answers with the downstream flags only.
#[repr(C)]
#[derive(Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
pub struct DownstreamFlagsResponse {
    pub flags: u8,
}

impl DownstreamFlagsResponse {
    pub fn new(downstream_link: bool) -> Self {
        Self {
            flags: if downstream_link {
                DOWNSTREAM_LINK_FLAG
            } else {
                0
            },
        }
    }

    pub const fn downstream_link(&self) -> bool {
        self.flags & DOWNSTREAM_LINK_FLAG != 0
    }
}
