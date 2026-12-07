use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned};

use crate::{ErrorKind, LANES_PER_UNIT, NUM_DEVICES_PER_LANE};

/// One lane's slot in an aggregated response: the lane status followed by one entry per device.
#[derive(Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[cfg_attr(any(feature = "impl-debug", test), derive(Debug))]
#[repr(C)]
pub struct LaneBlock<T> {
    pub status: u8,
    pub devices: [T; NUM_DEVICES_PER_LANE],
}

impl<T> LaneBlock<T> {
    pub fn status(&self) -> ErrorKind {
        ErrorKind::from(self.status)
    }

    pub fn set_status(&mut self, status: ErrorKind) {
        self.status = u8::from(status);
    }
}

/// One device's slot in an aggregated response: the device status followed by its body.
///
/// A status of 0 is not a valid [`ErrorKind`], so the Gateway leaves it there for devices that
/// did not answer.
#[derive(Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[cfg_attr(any(feature = "impl-debug", test), derive(Debug))]
#[repr(C)]
pub struct DeviceBlock<T> {
    pub status: u8,
    pub body: T,
}

impl<T> DeviceBlock<T> {
    pub fn status(&self) -> Option<ErrorKind> {
        (self.status != 0).then(|| ErrorKind::from(self.status))
    }

    pub fn set_status(&mut self, status: ErrorKind) {
        self.status = u8::from(status);
    }
}

/// The whole payload of an aggregated response: one [`LaneBlock`] per lane.
pub type LaneMap<T> = [LaneBlock<T>; LANES_PER_UNIT];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ReadSyncDiagResponse;

    #[test]
    fn a_device_block_is_the_status_byte_followed_by_the_body() {
        assert_eq!(
            size_of::<DeviceBlock<ReadSyncDiagResponse>>(),
            1 + size_of::<ReadSyncDiagResponse>()
        );
    }

    #[test]
    fn a_device_block_status_of_zero_means_no_response() {
        let mut block = DeviceBlock {
            status: 0,
            body: 0u8,
        };
        assert_eq!(block.status(), None);
        block.set_status(ErrorKind::NoError);
        assert_eq!(block.status(), Some(ErrorKind::NoError));
    }

    /// A lane block is the status byte immediately followed by the per-device entries, with no
    /// padding in between; the Gateway writes it and the client reads it as one array.
    #[test]
    fn a_lane_block_is_packed() {
        assert_eq!(size_of::<LaneBlock<u8>>(), 1 + NUM_DEVICES_PER_LANE);
        assert_eq!(
            size_of::<LaneBlock<ReadSyncDiagResponse>>(),
            1 + NUM_DEVICES_PER_LANE * size_of::<ReadSyncDiagResponse>()
        );
        assert_eq!(
            size_of::<LaneMap<ReadSyncDiagResponse>>(),
            LANES_PER_UNIT * size_of::<LaneBlock<ReadSyncDiagResponse>>()
        );
    }
}
