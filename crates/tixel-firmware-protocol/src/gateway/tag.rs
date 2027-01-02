use num_enum::{FromPrimitive, IntoPrimitive};

#[derive(Debug, Clone, Copy, PartialEq, Eq, FromPrimitive, IntoPrimitive)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[repr(u8)]
pub enum Tag {
    Discover = 0x01,
    AssignId = 0x02,
    UnblockDownstream = 0x03,
    EnableSync = 0x04,
    ReadLinkStatus = 0x05,
    ResetId = 0x06,
    ReadSyncStatus = 0x09,
    ReadDeviceInfo = 0x0B,
    GatewayWriteFirmwareBuf = 0x10,
    GatewayCheckFirmwareBuf = 0x11,
    GatewayFlashFirmware = 0x12,
    GatewayUpdateFirmware = 0x13,
    GatewayCommitFirmwareUpdate = 0x14,
    GatewayReadLastFault = 0x15,
    GatewayResetArray = 0x16,
    ArrayTransact = 0x17,
    GatewayReboot = 0x18,
    ConfigFailsafe = 0x19,
    ReadFailsafe = 0x1A,
    SetFirmwareConfig = 0x1C,
    ReadFirmwareVersion = 0x30,

    Echo = 0xF0,
    Heartbeat = 0xF1,

    #[num_enum(default)]
    Unknown = 0xFF,
}
