use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned, little_endian::U32};

#[repr(C)]
#[derive(Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
#[cfg_attr(any(feature = "impl-debug", test), derive(Debug))]
pub struct FaultSnapshot {
    pub panic_count: U32,
    pub fault_count: U32,
    pub last_kind: U32,
    pub last_line: U32,
    pub last_pc: U32,
    pub last_lr: U32,
    pub last_xpsr: U32,
    pub last_file_len: U32,
    pub last_file: [u8; Self::FAULT_FILE_BUF_LEN],
}

impl FaultSnapshot {
    pub const FAULT_FILE_BUF_LEN: usize = 32;

    pub const fn zeroed() -> Self {
        Self {
            panic_count: U32::ZERO,
            fault_count: U32::ZERO,
            last_kind: U32::ZERO,
            last_line: U32::ZERO,
            last_pc: U32::ZERO,
            last_lr: U32::ZERO,
            last_xpsr: U32::ZERO,
            last_file_len: U32::ZERO,
            last_file: [0u8; Self::FAULT_FILE_BUF_LEN],
        }
    }
}

const _: () = assert!(core::mem::size_of::<FaultSnapshot>() == 64);
