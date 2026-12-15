mod forward;

use tixel_protocol::{
    AssignIdRequest, CheckFirmwareBufRequest, DeviceInfoResponse, DownstreamFlagsResponse,
    ENABLE_SYNC_AT_MAX_LEAD_SEC, ENABLE_SYNC_AT_MIN_LEAD_SEC, EnableSyncAtWire, EnableSyncRequest,
    ErrorKind, FirmwareVersion, FlashFirmwareRequest, GATEWAY_UID_LEN, GatewayConfigPayload,
    LANES_PER_UNIT, NUM_BLOCKS_PER_LANE, ReadLastFaultResponse, SyncState, SyncStatus,
    SynchronizeResponse, Tag, TixelHeader, UnitInfoResponse, WriteBufRequest,
};
use zerocopy::{FromBytes, IntoBytes};

use crate::block::Block;
use crate::chain::WAVE_PERIOD;

pub const NUM_BLOCKS_PER_UNIT: usize = LANES_PER_UNIT * NUM_BLOCKS_PER_LANE;

const fn parse_version(s: &str) -> u16 {
    let bytes = s.as_bytes();
    let mut value = 0u16;
    let mut i = 0;
    while i < bytes.len() {
        value = value * 10 + (bytes[i] - b'0') as u16;
        i += 1;
    }
    value
}

pub const EMULATOR_FIRMWARE_VERSION: FirmwareVersion = FirmwareVersion::new(
    parse_version(env!("CARGO_PKG_VERSION_MAJOR")) as u8,
    parse_version(env!("CARGO_PKG_VERSION_MINOR")) as u8,
    parse_version(env!("CARGO_PKG_VERSION_PATCH")),
);

pub const EMULATOR_BOOTLOADER_VERSION: FirmwareVersion = FirmwareVersion::new(0, 1, 0);

const NS_PER_SEC: u64 = 1_000_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Delivery {
    pub(crate) broadcast: bool,
    pub(crate) elapsed_waves: u64,
}

pub struct Unit {
    index: u32,
    unit_id: Option<u8>,
    blocked: bool,
    downstream_link: bool,
    sync_enabled: bool,
    enable_seq: u8,
    config: GatewayConfigPayload,
    blocks: Vec<Block>,
}

type Reply = (ErrorKind, Vec<u8>);

fn ok(payload: Vec<u8>) -> Option<Reply> {
    Some((ErrorKind::NoError, payload))
}

fn err(kind: ErrorKind) -> Option<Reply> {
    Some((kind, Vec::new()))
}

impl Unit {
    pub(crate) fn new(index: u32, downstream_link: bool) -> Self {
        Self {
            index,
            unit_id: None,
            blocked: true,
            downstream_link,
            sync_enabled: true,
            enable_seq: 0,
            config: GatewayConfigPayload::DEFAULT,
            blocks: (0..NUM_BLOCKS_PER_UNIT)
                .map(|d| Block::new((d % NUM_BLOCKS_PER_LANE + 1) as u8))
                .collect(),
        }
    }

    #[must_use]
    pub const fn unit_id(&self) -> Option<u8> {
        self.unit_id
    }

    #[must_use]
    pub const fn is_blocking_downstream(&self) -> bool {
        self.blocked
    }

    #[must_use]
    pub const fn is_sync_enabled(&self) -> bool {
        self.sync_enabled
    }

    #[must_use]
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    pub(crate) fn tick(&mut self) {
        for block in &mut self.blocks {
            if self.sync_enabled {
                block.tick();
            } else {
                block.silence();
            }
        }
    }

    fn reset_id(&mut self) {
        self.unit_id = None;
        self.blocked = true;
    }

    fn reboot(&mut self) {
        self.reset_id();
        self.config = GatewayConfigPayload::DEFAULT;
        self.sync_enabled = true;
        self.enable_seq = 0;
    }

    pub(crate) fn handle(&mut self, datagram: &[u8], delivery: Delivery) -> Option<Vec<u8>> {
        let (mut header, payload) = TixelHeader::read_from_prefix(datagram).ok()?;
        let (error, body) = self.respond(header.tag, payload, delivery)?;
        header.set_error(error);
        Some([header.as_bytes(), &body].concat())
    }

    fn respond(&mut self, raw_tag: u8, payload: &[u8], delivery: Delivery) -> Option<Reply> {
        let tag = Tag::from(raw_tag);
        let assigned = self.unit_id.is_some();
        let assigned_only = matches!(
            tag,
            Tag::EnableSync
                | Tag::ReadSyncStatus
                | Tag::EnableSyncAt
                | Tag::Synchronize
                | Tag::ReleaseFailsafe
                | Tag::GatewaySetConfig
                | Tag::GatewayReadConfig
                | Tag::ReadUnitInfo
        ) || tag.is_array_forward()
            || (0x31..=0x3F).contains(&raw_tag);
        if assigned_only && !assigned {
            return None;
        }
        match tag {
            Tag::Discover => (!assigned).then(|| (ErrorKind::NoError, Vec::new())),
            Tag::AssignId => {
                let Ok((req, _)) = AssignIdRequest::read_from_prefix(payload) else {
                    return err(ErrorKind::InvalidPacketSize);
                };
                self.unit_id = Some(req.unit_id);
                ok(Vec::new())
            }
            Tag::UnblockDownstream if delivery.broadcast => None,
            Tag::UnblockDownstream => {
                self.blocked = false;
                ok(DownstreamFlagsResponse::new(self.downstream_link)
                    .as_bytes()
                    .to_vec())
            }
            Tag::ReadUnitInfo => {
                ok(
                    UnitInfoResponse::new(self.unit_id?, self.downstream_link, self.blocked, false)
                        .as_bytes()
                        .to_vec(),
                )
            }
            Tag::ResetId => {
                self.reset_id();
                ok(Vec::new())
            }
            Tag::EnableSync => {
                let Ok((req, _)) = EnableSyncRequest::read_from_prefix(payload) else {
                    return err(ErrorKind::InvalidPacketSize);
                };
                self.set_sync(req.enabled());
                ok(Vec::new())
            }
            Tag::EnableSyncAt => self.enable_sync_at(payload, delivery),
            Tag::Synchronize => self.synchronize(delivery),
            Tag::ReadSyncStatus => ok(self.sync_status(delivery).as_bytes().to_vec()),
            Tag::ReadFirmwareVersion => ok(EMULATOR_FIRMWARE_VERSION.as_bytes().to_vec()),
            Tag::ReadDeviceInfo => {
                let mut uid = [0; GATEWAY_UID_LEN];
                uid[..5].copy_from_slice(b"TXEMU");
                uid[8..].copy_from_slice(&self.index.to_le_bytes());
                ok(DeviceInfoResponse {
                    bootloader_version: EMULATOR_BOOTLOADER_VERSION,
                    uid,
                }
                .as_bytes()
                .to_vec())
            }
            Tag::Echo => ok(payload.to_vec()),
            Tag::GatewayWriteFirmwareBuf => match WriteBufRequest::read_from_prefix(payload) {
                Ok((req, data)) if usize::from(req.len.get()) <= data.len() => ok(Vec::new()),
                _ => err(ErrorKind::InvalidPacketSize),
            },
            Tag::GatewayCheckFirmwareBuf
                if payload.len() < size_of::<CheckFirmwareBufRequest>() =>
            {
                err(ErrorKind::InvalidPacketSize)
            }
            Tag::GatewayFlashFirmware if payload.len() < size_of::<FlashFirmwareRequest>() => {
                err(ErrorKind::InvalidPacketSize)
            }
            Tag::GatewayCheckFirmwareBuf
            | Tag::GatewayFlashFirmware
            | Tag::GatewayUpdateFirmware
            | Tag::GatewayCommitFirmwareUpdate
            | Tag::ReleaseFailsafe => ok(Vec::new()),
            Tag::GatewayReadLastFault => ok(vec![0; size_of::<ReadLastFaultResponse>()]),
            Tag::GatewayResetArray => {
                self.sync_enabled = false;
                self.blocks.iter_mut().for_each(Block::power_cycle);
                ok(Vec::new())
            }
            Tag::GatewayReboot => {
                if delivery.broadcast {
                    return None;
                }
                self.reboot();
                ok(Vec::new())
            }
            Tag::GatewaySetConfig => self.set_config(payload),
            Tag::GatewayReadConfig => ok(self.config.as_bytes().to_vec()),
            _ if tag.is_array_forward() => self.forward(tag, payload),
            _ if delivery.broadcast => None,
            _ => err(ErrorKind::NotSupportedTag),
        }
    }

    fn set_sync(&mut self, enabled: bool) {
        if enabled {
            self.enable_seq = self.enable_seq.wrapping_add(1);
        }
        self.sync_enabled = enabled;
    }

    fn sync_status(&self, delivery: Delivery) -> SyncStatus {
        let elapsed_ns = delivery.elapsed_waves * WAVE_PERIOD.as_nanos() as u64;
        SyncStatus {
            state: SyncState::Locked,
            stopped_by_sync_loss: false,
            enable_late_periods: 0,
            enable_seq: self.enable_seq,
            lock_streak: 0.into(),
            phase_err_ticks: 0.into(),
            pps_edge_count: 0.into(),
            holdover_seconds: 0.into(),
            sync_loss_stops: 0.into(),
            phc_sec: ((elapsed_ns / NS_PER_SEC) as u32).into(),
            phc_ns: ((elapsed_ns % NS_PER_SEC) as u32).into(),
            timed_enable_missed: 0.into(),
        }
    }

    fn synchronize(&mut self, delivery: Delivery) -> Option<Reply> {
        self.set_sync(false);
        let (kind, body) = self.forward(Tag::ArrayRealign, &[])?;
        if kind != ErrorKind::NoError {
            return Some((kind, body));
        }
        self.set_sync(true);
        let edge_sec = self.sync_status(delivery).phc_sec.get() + 1;
        ok(SynchronizeResponse::new(edge_sec, 0).as_bytes().to_vec())
    }

    fn enable_sync_at(&mut self, payload: &[u8], delivery: Delivery) -> Option<Reply> {
        let Ok((req, _)) = EnableSyncAtWire::read_from_prefix(payload) else {
            return err(ErrorKind::InvalidPacketSize);
        };
        let mut seconds = [0u8; 8];
        seconds[..6].copy_from_slice(&req.seconds);
        let target = u64::from_le_bytes(seconds);
        let now = u64::from(self.sync_status(delivery).phc_sec.get());
        let lead = target.saturating_sub(now);
        let in_range = target > now
            && lead >= u64::from(ENABLE_SYNC_AT_MIN_LEAD_SEC)
            && lead <= u64::from(ENABLE_SYNC_AT_MAX_LEAD_SEC);
        if req.nanos.get() != 0 || !in_range {
            return err(ErrorKind::InvalidSyncTime);
        }
        self.set_sync(true);
        ok(Vec::new())
    }

    fn set_config(&mut self, payload: &[u8]) -> Option<Reply> {
        let Ok(config) = GatewayConfigPayload::read_from_bytes(payload) else {
            return err(ErrorKind::InvalidPacketSize);
        };
        let watchdog = self.config.watchdog_timeout_ms.get();
        let locked = watchdog != 0 && config.watchdog_timeout_ms.get() != watchdog;
        if config.validate().is_err() || locked {
            return err(ErrorKind::InvalidConfig);
        }
        self.config = config;
        ok(Vec::new())
    }
}
