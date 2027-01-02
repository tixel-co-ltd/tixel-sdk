use tixel_firmware_protocol::{FirmwareVersion, array, gateway};

use crate::command::Command;

#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub struct ReadFirmwareVersion;

impl Command for ReadFirmwareVersion {
    type Output = Vec<FirmwareVersion>;

    async fn run(self, c: &crate::controller::Controller) -> Result<Self::Output, crate::Error> {
        let gateway_firmware = c.send(gateway::instruction::ReadFirmwareVersion).await?;
        let array_firmware = c
            .array_broadcast(array::instruction::ReadFirmwareVersion)
            .await?;

        for (i, (gateway_version, array)) in gateway_firmware
            .iter()
            .zip(array_firmware.iter())
            .enumerate()
        {
            for array_version in array {
                if gateway_version != array_version {
                    return Err(crate::Error::FirmwareVersionMismatch { device: i });
                }
            }
        }

        Ok(gateway_firmware)
    }
}
