mod enumerate;

use std::vec::Vec;

pub use enumerate::{DiscoveryError, UnitEntry};

use crate::transport::Transport;
use crate::udp::NetworkError;

use enumerate::{Enumerator, EnumeratorConfig};

pub(crate) async fn open<T: Transport>(
    transport: &T,
    expected_units: usize,
) -> Result<(Vec<UnitEntry>, u16), NetworkError> {
    let mut enumerator = Enumerator::new(transport, EnumeratorConfig::default());
    let units = enumerator
        .enumerate()
        .await
        .map_err(NetworkError::Discovery)?;
    if units.len() != expected_units {
        return Err(NetworkError::DeviceCountMismatch {
            expected: expected_units,
            found: units.len(),
        });
    }
    tracing::info!(devices = units.len(), "discovered the devices");
    Ok((units, enumerator.msg_id))
}
