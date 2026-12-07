pub const TRANSITION_MODE_IMMEDIATE: u8 = 0;
pub const TRANSITION_MODE_SYNC_IDX: u8 = 1;
pub const TRANSITION_MODE_EXT: u8 = 2;

#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[cfg_attr(any(feature = "impl-debug", test), derive(Debug))]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TransitionMode {
    #[default]
    Immediate,
    SyncIdx,
    Ext,
}

impl TransitionMode {
    #[must_use]
    pub const fn from_wire(raw: u8) -> Option<Self> {
        match raw {
            TRANSITION_MODE_IMMEDIATE => Some(Self::Immediate),
            TRANSITION_MODE_SYNC_IDX => Some(Self::SyncIdx),
            TRANSITION_MODE_EXT => Some(Self::Ext),
            _ => None,
        }
    }

    #[must_use]
    pub const fn to_wire(self) -> u8 {
        match self {
            Self::Immediate => TRANSITION_MODE_IMMEDIATE,
            Self::SyncIdx => TRANSITION_MODE_SYNC_IDX,
            Self::Ext => TRANSITION_MODE_EXT,
        }
    }
}
