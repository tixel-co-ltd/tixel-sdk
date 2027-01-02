use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout};

#[repr(C)]
#[derive(
    Clone, Copy, PartialEq, Eq, PartialOrd, Ord, FromBytes, IntoBytes, Immutable, KnownLayout,
)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[cfg_attr(any(feature = "impl-debug", test), derive(Debug))]
pub struct FirmwareVersion {
    pub major: u8,
    pub minor: u8,
    pub patch: u16,
}

impl FirmwareVersion {
    pub const UNKNOWN: Self = Self {
        major: u8::MAX,
        minor: u8::MAX,
        patch: u16::MAX,
    };
}

#[cfg(feature = "impl-debug")]
impl core::fmt::Display for FirmwareVersion {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

pub const fn __parse_decimal_u16(s: &str) -> u16 {
    let bytes = s.as_bytes();
    let mut result: u16 = 0;
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        assert!(c >= b'0' && c <= b'9', "non-digit in version field");
        result = result
            .checked_mul(10)
            .expect("version field overflow")
            .checked_add((c - b'0') as u16)
            .expect("version field overflow");
        i += 1;
    }
    result
}

pub const fn __parse_decimal_u8(s: &str) -> u8 {
    let v = __parse_decimal_u16(s);
    assert!(v <= u8::MAX as u16, "version field exceeds u8 range");
    v as u8
}

#[macro_export]
macro_rules! firmware_version_from_cargo {
    () => {{
        const _PRE: &str = env!("CARGO_PKG_VERSION_PRE");
        const _: () = assert!(
            _PRE.is_empty(),
            "firmware crate version must not contain a pre-release identifier",
        );
        $crate::version::FirmwareVersion {
            major: $crate::version::__parse_decimal_u8(env!("CARGO_PKG_VERSION_MAJOR")),
            minor: $crate::version::__parse_decimal_u8(env!("CARGO_PKG_VERSION_MINOR")),
            patch: $crate::version::__parse_decimal_u16(env!("CARGO_PKG_VERSION_PATCH")),
        }
    }};
}
