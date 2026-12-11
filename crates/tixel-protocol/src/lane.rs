use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned};

use crate::{ErrorKind, LANES_PER_UNIT, NUM_BLOCKS_PER_LANE};

/// One lane's slot in an aggregated response: the lane status followed by one entry per block.
#[derive(Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[cfg_attr(any(feature = "impl-debug", test), derive(Debug))]
#[repr(C)]
pub struct LaneSlot<T> {
    pub status: u8,
    pub blocks: [T; NUM_BLOCKS_PER_LANE],
}

impl<T> LaneSlot<T> {
    pub fn status(&self) -> ErrorKind {
        ErrorKind::from(self.status)
    }

    pub fn set_status(&mut self, status: ErrorKind) {
        self.status = u8::from(status);
    }
}

/// One block's slot in an aggregated response: the block status followed by its body.
///
/// A status of 0 is not a valid [`ErrorKind`], so the Gateway leaves it there for blocks that
/// did not answer.
#[derive(Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[cfg_attr(any(feature = "impl-debug", test), derive(Debug))]
#[repr(C)]
pub struct BlockSlot<T> {
    pub status: u8,
    pub body: T,
}

impl<T> BlockSlot<T> {
    pub fn status(&self) -> Option<ErrorKind> {
        (self.status != 0).then(|| ErrorKind::from(self.status))
    }

    pub fn set_status(&mut self, status: ErrorKind) {
        self.status = u8::from(status);
    }
}

/// The whole payload of an aggregated response: one [`LaneSlot`] per lane.
pub type LaneMap<T> = [LaneSlot<T>; LANES_PER_UNIT];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ReadSyncDiagResponse;

    #[test]
    fn a_block_slot_is_the_status_byte_followed_by_the_body() {
        assert_eq!(
            size_of::<BlockSlot<ReadSyncDiagResponse>>(),
            1 + size_of::<ReadSyncDiagResponse>()
        );
    }

    #[test]
    fn a_block_slot_status_of_zero_means_no_response() {
        let mut block = BlockSlot {
            status: 0,
            body: 0u8,
        };
        assert_eq!(block.status(), None);
        block.set_status(ErrorKind::NoError);
        assert_eq!(block.status(), Some(ErrorKind::NoError));
    }

    /// A lane block is the status byte immediately followed by the per-block entries, with no
    /// padding in between; the Gateway writes it and the client reads it as one array.
    #[test]
    fn a_lane_slot_is_packed() {
        assert_eq!(size_of::<LaneSlot<u8>>(), 1 + NUM_BLOCKS_PER_LANE);
        assert_eq!(
            size_of::<LaneSlot<ReadSyncDiagResponse>>(),
            1 + NUM_BLOCKS_PER_LANE * size_of::<ReadSyncDiagResponse>()
        );
        assert_eq!(
            size_of::<LaneMap<ReadSyncDiagResponse>>(),
            LANES_PER_UNIT * size_of::<LaneSlot<ReadSyncDiagResponse>>()
        );
    }
}
