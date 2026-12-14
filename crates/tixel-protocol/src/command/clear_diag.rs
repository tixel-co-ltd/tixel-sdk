use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned};

pub const CLEAR_DIAG_SYNC: u8 = 1 << 0;
pub const CLEAR_DIAG_RELAY: u8 = 1 << 1;
pub const CLEAR_DIAG_FAULT: u8 = 1 << 2;

pub const CLEAR_DIAG_ALL: u8 = CLEAR_DIAG_SYNC | CLEAR_DIAG_RELAY | CLEAR_DIAG_FAULT;

#[repr(C)]
#[derive(Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
pub struct ClearDiagRequest {
    pub targets: u8,
}

const _: () = assert!(size_of::<ClearDiagRequest>() == 1);

impl ClearDiagRequest {
    #[must_use]
    pub const fn is_valid(&self) -> bool {
        self.targets != 0 && self.targets & !CLEAR_DIAG_ALL == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_target_has_its_own_bit() {
        assert_eq!(CLEAR_DIAG_SYNC | CLEAR_DIAG_RELAY | CLEAR_DIAG_FAULT, 0b111);
        assert_eq!(CLEAR_DIAG_ALL, 0b111);
    }

    #[test]
    fn a_request_naming_no_target_is_rejected() {
        assert!(!ClearDiagRequest { targets: 0 }.is_valid());
    }

    #[test]
    fn a_request_naming_an_undefined_target_is_rejected() {
        assert!(!ClearDiagRequest { targets: 0b1000 }.is_valid());
        assert!(
            !ClearDiagRequest {
                targets: CLEAR_DIAG_ALL | 0b1000,
            }
            .is_valid()
        );
    }

    #[test]
    fn a_request_naming_known_targets_is_accepted() {
        assert!(
            ClearDiagRequest {
                targets: CLEAR_DIAG_SYNC
            }
            .is_valid()
        );
        assert!(
            ClearDiagRequest {
                targets: CLEAR_DIAG_ALL
            }
            .is_valid()
        );
    }
}
