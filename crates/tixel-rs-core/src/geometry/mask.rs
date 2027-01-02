use super::Geometry;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum TransducerMask<'a> {
    #[default]
    AllEnabled,
    Masked(&'a [Vec<bool>]),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum TransducerMaskError {
    #[error("the mask has {got} device slots but the geometry has {expected} devices")]
    DeviceCountMismatch { got: usize, expected: usize },
    #[error(
        "the mask slot for device {device} has {got} transducers but the device has {expected}"
    )]
    TransducerCountMismatch {
        device: usize,
        got: usize,
        expected: usize,
    },
}

impl TransducerMask<'_> {
    pub fn validate(self, geometry: &Geometry) -> Result<(), TransducerMaskError> {
        match self {
            Self::AllEnabled => Ok(()),
            Self::Masked(m) => {
                if m.len() != geometry.num_devices() {
                    return Err(TransducerMaskError::DeviceCountMismatch {
                        got: m.len(),
                        expected: geometry.num_devices(),
                    });
                }
                for (device, (row, dev)) in m.iter().zip(geometry.iter()).enumerate() {
                    if row.len() != dev.num_transducers() {
                        return Err(TransducerMaskError::TransducerCountMismatch {
                            device,
                            got: row.len(),
                            expected: dev.num_transducers(),
                        });
                    }
                }
                Ok(())
            }
        }
    }

    #[must_use]
    pub fn is_enabled(self, device: usize, transducer: usize) -> bool {
        match self {
            Self::AllEnabled => true,
            Self::Masked(m) => m[device][transducer],
        }
    }

    #[must_use]
    pub fn num_enabled(self, geometry: &Geometry) -> usize {
        match self {
            Self::AllEnabled => geometry.num_transducers(),
            Self::Masked(m) => m.iter().flatten().filter(|&&b| b).count(),
        }
    }
}
