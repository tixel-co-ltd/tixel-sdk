mod enumerate;

use alloc::vec::Vec;

pub use enumerate::{InitError, UnitEntry};

use crate::transport::Transport;
use crate::udp::UdpError;

use enumerate::{Initializer, InitializerConfig};

pub(crate) async fn open<T: Transport>(
    transport: &T,
    expected_units: usize,
) -> Result<(Vec<UnitEntry>, u16), UdpError> {
    let mut initializer = Initializer::new(transport, InitializerConfig::default());
    let units = initializer
        .initialize()
        .await
        .map_err(UdpError::Discovery)?;
    if units.len() != expected_units {
        return Err(UdpError::DeviceCountMismatch {
            expected: expected_units,
            found: units.len(),
        });
    }
    tracing::info!(devices = units.len(), "discovered the devices");
    Ok((units, initializer.msg_id))
}
