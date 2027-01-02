use tixel_firmware_protocol::{array, gateway};

use crate::command::Command;

#[derive(Debug, Clone, Copy)]
pub struct ReadUnitInfo;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitInfo {
    pub gateway: gateway::DeviceInfo,
    pub array: Vec<array::DeviceInfo>,
}

impl Command for ReadUnitInfo {
    type Output = Vec<UnitInfo>;

    async fn run(self, c: &crate::controller::Controller) -> Result<Self::Output, crate::Error> {
        let gateways = c.send(gateway::instruction::ReadDeviceInfo).await?;
        let arrays = c
            .array_broadcast(array::instruction::ReadDeviceInfo)
            .await?;
        Ok(gateways
            .into_iter()
            .zip(arrays)
            .map(|(gateway, array)| UnitInfo { gateway, array })
            .collect())
    }
}
