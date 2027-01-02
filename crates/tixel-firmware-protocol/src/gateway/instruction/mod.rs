mod array;
mod assign_id;
mod config_failsafe;
mod discover;
mod echo;
mod enable_sync;
mod gateway_firmware;
mod read_device_info;
mod read_failsafe;
mod read_firmware_version;
mod read_last_fault;
mod read_link_status;
mod read_sync_status;
mod reset_id;
mod set_firmware_config;
mod unblock_downstream;

pub use array::{ArrayTransact, ArrayTransactHeader, BlockReply, GatewayResetArray};
pub use assign_id::{AssignId, AssignIdResponse};
pub use config_failsafe::ConfigFailsafe;
pub use discover::{Discover, DiscoverResponse};
pub use echo::Echo;
pub use enable_sync::EnableSync;
pub use gateway_firmware::{
    GatewayCheckFirmwareBuf, GatewayCommitFirmwareUpdate, GatewayFlashFirmware, GatewayReboot,
    GatewayUpdateFirmware, GatewayWriteFirmwareBuf,
};
pub use read_device_info::ReadDeviceInfo;
pub use read_failsafe::{ReadFailsafe, ReadFailsafeResponse};
pub use read_firmware_version::ReadFirmwareVersion;
pub use read_last_fault::ReadLastFault;
pub use read_link_status::{ReadLinkStatus, ReadLinkStatusResponse};
pub use read_sync_status::ReadSyncStatus;
pub use reset_id::{ResetId, ResetIdResponse};
pub use set_firmware_config::SetFirmwareConfig;
pub use unblock_downstream::{UnblockDownstream, UnblockDownstreamResponse};

pub trait GatewayInstruction: zerocopy::IntoBytes + zerocopy::Immutable {
    type Response: zerocopy::FromBytes;

    fn tag() -> crate::gateway::Tag;
}
