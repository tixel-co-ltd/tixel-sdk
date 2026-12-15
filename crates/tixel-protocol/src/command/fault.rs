use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned, little_endian::U32};

pub const FAULT_FILE_BUF_LEN: usize = 32;

pub const FAULT_KIND_NONE: u32 = 0;
pub const FAULT_KIND_PANIC: u32 = 1;
pub const FAULT_KIND_HARDFAULT: u32 = 2;
pub const FAULT_KIND_SPURIOUS_IRQ: u32 = 3;
pub const FAULT_KIND_CORE1_PANIC: u32 = 4;
pub const FAULT_KIND_CORE1_HARDFAULT: u32 = 5;
pub const FAULT_KIND_CORE1_SPURIOUS_IRQ: u32 = 6;
pub const FAULT_KIND_CLOCK_MISMATCH: u32 = 7;
pub const FAULT_KIND_BOOTLOADER_PREPARE: u32 = 8;
pub const FAULT_KIND_WATCHDOG_RESET: u32 = 9;

#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(any(feature = "impl-debug", test), derive(Debug))]
pub enum FaultKind {
    None,
    Panic,
    HardFault,
    /// An interrupt with no bound handler fired; `last_line` holds the IRQ number.
    SpuriousIrq,
    /// Raised on the Array's second core, which keeps its own slot in the record. Carries no
    /// `last_file`.
    Core1Panic,
    Core1HardFault,
    /// `last_line` holds the IRQ number.
    Core1SpuriousIrq,
    /// The measured clocks did not match the values the firmware was built for. `last_pc` holds
    /// the measured `clk_sys` and `last_lr` the measured `clk_peri`, both in Hz. Core 1 was never
    /// started, so the module emits no waveform.
    ClockMismatch,
    /// The bootloader could not hand control to the application. `last_line` holds one of the
    /// `BOOT_ERROR_*` codes; for [`BOOT_ERROR_FAULT`] the `last_pc` / `last_lr` / `last_xpsr`
    /// fields hold the bootloader's exception frame.
    BootloaderPrepare,
    WatchdogReset,
    Unknown(u32),
}

impl From<u32> for FaultKind {
    fn from(v: u32) -> Self {
        match v {
            FAULT_KIND_NONE => Self::None,
            FAULT_KIND_PANIC => Self::Panic,
            FAULT_KIND_HARDFAULT => Self::HardFault,
            FAULT_KIND_SPURIOUS_IRQ => Self::SpuriousIrq,
            FAULT_KIND_CORE1_PANIC => Self::Core1Panic,
            FAULT_KIND_CORE1_HARDFAULT => Self::Core1HardFault,
            FAULT_KIND_CORE1_SPURIOUS_IRQ => Self::Core1SpuriousIrq,
            FAULT_KIND_CLOCK_MISMATCH => Self::ClockMismatch,
            FAULT_KIND_BOOTLOADER_PREPARE => Self::BootloaderPrepare,
            FAULT_KIND_WATCHDOG_RESET => Self::WatchdogReset,
            other => Self::Unknown(other),
        }
    }
}

/// `last_line` values for [`FaultKind::BootloaderPrepare`]. 1 and 2 mirror `embassy_boot::BootError`;
/// 3 means the reset vector of the committed ACTIVE image failed the bootloader's check; 4 means
/// the crystal oscillator did not start; 5 means the bootloader itself hard faulted.
pub const BOOT_ERROR_FLASH: u32 = 1;
pub const BOOT_ERROR_BAD_MAGIC: u32 = 2;
pub const BOOT_ERROR_INVALID_IMAGE: u32 = 3;
pub const BOOT_ERROR_CLOCK: u32 = 4;
pub const BOOT_ERROR_FAULT: u32 = 5;

/// The panic / hard fault record kept across a reset. Both the Gateway and every Array Module
/// answer their read-last-fault command with this exact record.
#[repr(C)]
#[derive(Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
pub struct ReadLastFaultResponse {
    pub panic_count: U32,
    pub hardfault_count: U32,
    pub last_kind: U32,
    pub last_line: U32,
    pub last_pc: U32,
    pub last_lr: U32,
    pub last_xpsr: U32,
    pub last_file_len: U32,
    pub last_file: [u8; FAULT_FILE_BUF_LEN],
}

impl ReadLastFaultResponse {
    pub const fn zeroed() -> Self {
        Self {
            panic_count: U32::ZERO,
            hardfault_count: U32::ZERO,
            last_kind: U32::ZERO,
            last_line: U32::ZERO,
            last_pc: U32::ZERO,
            last_lr: U32::ZERO,
            last_xpsr: U32::ZERO,
            last_file_len: U32::ZERO,
            last_file: [0u8; FAULT_FILE_BUF_LEN],
        }
    }

    pub fn kind(&self) -> FaultKind {
        FaultKind::from(self.last_kind.get())
    }

    /// The recorded panic location, truncated to the last [`FAULT_FILE_BUF_LEN`] bytes.
    pub fn file_tail(&self) -> &[u8] {
        let len = (self.last_file_len.get() as usize).min(FAULT_FILE_BUF_LEN);
        &self.last_file[..len]
    }

    pub fn has_fault(&self) -> bool {
        self.kind() != FaultKind::None
    }
}

const _: () = assert!(core::mem::size_of::<ReadLastFaultResponse>() == 64);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_named_kind_decodes_and_the_rest_stay_unknown() {
        assert_eq!(FaultKind::from(FAULT_KIND_NONE), FaultKind::None);
        assert_eq!(FaultKind::from(FAULT_KIND_PANIC), FaultKind::Panic);
        assert_eq!(FaultKind::from(FAULT_KIND_HARDFAULT), FaultKind::HardFault);
        assert_eq!(
            FaultKind::from(FAULT_KIND_SPURIOUS_IRQ),
            FaultKind::SpuriousIrq
        );
        assert_eq!(
            FaultKind::from(FAULT_KIND_CORE1_PANIC),
            FaultKind::Core1Panic
        );
        assert_eq!(
            FaultKind::from(FAULT_KIND_CORE1_HARDFAULT),
            FaultKind::Core1HardFault
        );
        assert_eq!(
            FaultKind::from(FAULT_KIND_CORE1_SPURIOUS_IRQ),
            FaultKind::Core1SpuriousIrq
        );
        assert_eq!(
            FaultKind::from(FAULT_KIND_CLOCK_MISMATCH),
            FaultKind::ClockMismatch
        );
        assert_eq!(
            FaultKind::from(FAULT_KIND_BOOTLOADER_PREPARE),
            FaultKind::BootloaderPrepare
        );
        assert_eq!(
            FaultKind::from(FAULT_KIND_WATCHDOG_RESET),
            FaultKind::WatchdogReset
        );
        assert_eq!(FaultKind::from(10), FaultKind::Unknown(10));
    }
}
