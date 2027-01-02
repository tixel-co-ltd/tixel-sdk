use zerocopy::{Immutable, IntoBytes};

use super::GatewayInstruction;
use crate::gateway::{SyncStatus, Tag};

#[derive(Debug, Clone, Copy, IntoBytes, Immutable)]
#[repr(C)]
pub struct ReadSyncStatus;

impl GatewayInstruction for ReadSyncStatus {
    type Response = SyncStatus;

    fn tag() -> Tag {
        Tag::ReadSyncStatus
    }
}
