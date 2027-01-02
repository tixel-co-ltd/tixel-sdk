use zerocopy::{Immutable, IntoBytes};

use super::GatewayInstruction;
use crate::gateway::{FaultSnapshot, Tag};

#[derive(Debug, Clone, Copy, IntoBytes, Immutable)]
#[repr(C)]
pub struct ReadLastFault;

impl GatewayInstruction for ReadLastFault {
    type Response = FaultSnapshot;

    fn tag() -> Tag {
        Tag::GatewayReadLastFault
    }
}
