use std::string::String;
use std::vec::Vec;

use bytes::BytesMut;
use tixel_protocol::{
    BOOT_ERROR_BAD_MAGIC, BOOT_ERROR_CLOCK, BOOT_ERROR_FAULT, BOOT_ERROR_FLASH,
    BOOT_ERROR_INVALID_IMAGE, FAULT_FILE_BUF_LEN, FaultKind, LaneMap, NUM_BLOCKS_PER_LANE,
    ReadLastFaultResponse,
};
use tixel_rs_core::protocol::ErrorKind;
use zerocopy::FromBytes;

use crate::instruction::{
    Instruction, Response, ResponseError, RxFrame, Tag, check_response_error,
};

/// The `.fault_info` record a gateway or an array module reports. Both firmwares keep the
/// same record, so the host has one type for it.
#[derive(Debug, Clone)]
pub struct FaultInfo {
    pub panic_count: u32,
    pub hardfault_count: u32,
    pub last_kind: FaultKind,
    pub last_line: u32,
    pub last_pc: u32,
    pub last_lr: u32,
    pub last_xpsr: u32,
    pub last_file_len: u32,
    pub last_file_tail: String,
}

impl From<&ReadLastFaultResponse> for FaultInfo {
    fn from(wire: &ReadLastFaultResponse) -> Self {
        Self {
            panic_count: wire.panic_count.get(),
            hardfault_count: wire.hardfault_count.get(),
            last_kind: wire.kind(),
            last_line: wire.last_line.get(),
            last_pc: wire.last_pc.get(),
            last_lr: wire.last_lr.get(),
            last_xpsr: wire.last_xpsr.get(),
            last_file_len: wire.last_file_len.get(),
            last_file_tail: String::from_utf8_lossy(wire.file_tail()).into_owned(),
        }
    }
}

impl FaultInfo {
    #[must_use]
    pub fn has_fault(&self) -> bool {
        self.last_kind != FaultKind::None
    }
}

impl std::fmt::Display for FaultInfo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "panic={} hardfault={} kind={:?}",
            self.panic_count, self.hardfault_count, self.last_kind
        )?;
        match self.last_kind {
            FaultKind::Panic => {
                let marker = if self.last_file_len as usize > FAULT_FILE_BUF_LEN {
                    "\u{2026}"
                } else {
                    ""
                };
                write!(
                    f,
                    " at {}{}:{}",
                    marker, self.last_file_tail, self.last_line
                )?;
            }
            FaultKind::HardFault | FaultKind::Core1HardFault => {
                write!(
                    f,
                    " at pc=0x{:08x} lr=0x{:08x} xpsr=0x{:08x}",
                    self.last_pc, self.last_lr, self.last_xpsr
                )?;
            }
            FaultKind::SpuriousIrq | FaultKind::Core1SpuriousIrq => {
                write!(f, " on irq {}", self.last_line as i32)?;
            }
            FaultKind::Core1Panic => {
                write!(f, " at line {}", self.last_line)?;
            }
            FaultKind::ClockMismatch => {
                write!(
                    f,
                    " with clk_sys={} Hz clk_peri={} Hz",
                    self.last_pc, self.last_lr
                )?;
            }
            FaultKind::BootloaderPrepare => {
                let cause = match self.last_line {
                    BOOT_ERROR_FLASH => "flash access",
                    BOOT_ERROR_BAD_MAGIC => "bad state magic",
                    BOOT_ERROR_INVALID_IMAGE => "invalid image",
                    BOOT_ERROR_CLOCK => "crystal oscillator did not start",
                    BOOT_ERROR_FAULT => "bootloader fault",
                    _ => "unknown",
                };
                write!(f, " ({}, code {})", cause, self.last_line)?;
                if self.last_line == BOOT_ERROR_FAULT {
                    write!(f, " at pc=0x{:08x} lr=0x{:08x}", self.last_pc, self.last_lr)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

pub struct GatewayReadLastFault;

pub struct GatewayReadLastFaultResponse;

impl Instruction for GatewayReadLastFault {
    type Response = GatewayReadLastFaultResponse;

    fn tag() -> Tag {
        Tag::GatewayReadLastFault
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        GatewayReadLastFaultResponse
    }
}

impl Response for GatewayReadLastFaultResponse {
    type Output = FaultInfo;

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, ResponseError> {
        check_response_error(&frame)?;
        let (wire, _) = ReadLastFaultResponse::ref_from_prefix(&frame.payload)
            .map_err(|_| ResponseError::InvalidResponse)?;
        Ok(FaultInfo::from(wire))
    }
}

#[derive(Debug, Clone)]
pub struct LaneFaultInfo {
    pub status: ErrorKind,
    pub blocks: [FaultInfo; NUM_BLOCKS_PER_LANE],
}

pub struct ArrayReadLastFault;

pub struct ArrayReadLastFaultResponse;

impl Instruction for ArrayReadLastFault {
    type Response = ArrayReadLastFaultResponse;

    fn tag() -> Tag {
        Tag::ArrayReadLastFault
    }

    fn serialize(&self, _buf: &mut BytesMut) {}

    fn create_response(&self) -> Self::Response {
        ArrayReadLastFaultResponse
    }
}

impl Response for ArrayReadLastFaultResponse {
    type Output = Vec<LaneFaultInfo>;

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, ResponseError> {
        let (lanes, _) = <LaneMap<ReadLastFaultResponse>>::ref_from_prefix(&frame.payload)
            .map_err(|_| ResponseError::InvalidResponse)?;
        Ok(lanes
            .iter()
            .map(|lane| LaneFaultInfo {
                status: lane.status(),
                blocks: std::array::from_fn(|dev| FaultInfo::from(&lane.blocks[dev])),
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(last_kind: FaultKind) -> FaultInfo {
        FaultInfo {
            panic_count: 0,
            hardfault_count: 0,
            last_kind,
            last_line: 0,
            last_pc: 0,
            last_lr: 0,
            last_xpsr: 0,
            last_file_len: 0,
            last_file_tail: String::new(),
        }
    }

    #[test]
    fn a_clock_mismatch_shows_both_measured_frequencies() {
        let mut fault = info(FaultKind::ClockMismatch);
        fault.last_pc = 123_000_000;
        fault.last_lr = 48_000_000;
        assert_eq!(
            fault.to_string(),
            "panic=0 hardfault=0 kind=ClockMismatch with clk_sys=123000000 Hz clk_peri=48000000 Hz"
        );
    }

    #[test]
    fn a_bootloader_prepare_failure_names_its_boot_error() {
        let mut fault = info(FaultKind::BootloaderPrepare);
        fault.last_line = BOOT_ERROR_BAD_MAGIC;
        assert!(fault.to_string().ends_with("(bad state magic, code 2)"));
        fault.last_line = BOOT_ERROR_FLASH;
        assert!(fault.to_string().ends_with("(flash access, code 1)"));
        fault.last_line = BOOT_ERROR_INVALID_IMAGE;
        assert!(fault.to_string().ends_with("(invalid image, code 3)"));
        fault.last_line = BOOT_ERROR_CLOCK;
        assert!(
            fault
                .to_string()
                .ends_with("(crystal oscillator did not start, code 4)")
        );
        fault.last_line = 7;
        assert!(fault.to_string().ends_with("(unknown, code 7)"));
    }

    #[test]
    fn a_bootloader_fault_shows_where_the_bootloader_stopped() {
        let mut fault = info(FaultKind::BootloaderPrepare);
        fault.last_line = BOOT_ERROR_FAULT;
        fault.last_pc = 0x1000_0f12;
        fault.last_lr = 0x1000_0a01;
        fault.last_xpsr = 0x6100_0003;
        assert!(
            fault
                .to_string()
                .ends_with("(bootloader fault, code 5) at pc=0x10000f12 lr=0x10000a01")
        );
    }
}
