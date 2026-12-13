use tixel_protocol::{
    ARRAY_ECHO_SLOT_MAX, ARRAY_UID_LEN, ArrayDeviceInfo, AssignIdRequest, BumpMacSaltRequest,
    CheckFirmwareBufRequest, ClearDiagRequest, ConfigFociTransducersRequest, DeviceInfoResponse,
    DownstreamFlagsResponse, ENABLE_SYNC_AT_MAX_LEAD_SEC, ENABLE_SYNC_AT_MIN_LEAD_SEC,
    EnableSyncAtWire, EnableSyncRequest, ErrorKind, FOCI_TRANSDUCER_TABLE_SIZE, FirmwareVersion,
    FlashFirmwareRequest, FocusWord, GATEWAY_UID_LEN, GatewayConfigPayload, LANES_PER_UNIT,
    MAX_FOCI, NUM_BLOCKS_PER_LANE, OUTPUT_MASK_LANE_SIZE, PATTERN_DATA_SIZE,
    PATTERN_FUSED_LANE_SIZE, PATTERN_MAX_SAMPLES, PWE_TABLE_SIZE, ReadLastFaultResponse,
    ReadPhaseCorrectionResponse, ReadRelayDiagResponse, ReadSyncDiagResponse, SyncState,
    SyncStatus, Tag, TixelHeader, UnitInfoResponse, WriteBufRequest, WriteFirmwareBufRequest,
    WritePatternComponentRequest, WritePatternFociRequest, WritePatternFusedRequest,
};
use zerocopy::{FromBytes, IntoBytes, TryFromBytes};

use crate::block::Block;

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

const WAVE_NS: u64 = 25_000;
const UART_PAYLOAD_SIZE: usize = 144;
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
    mac_salt: u32,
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

fn lane_slots(body_len: usize, block_body: bool, status: &[ErrorKind]) -> Vec<u8> {
    let mut out = Vec::new();
    for lane in status.chunks(NUM_BLOCKS_PER_LANE) {
        out.push(u8::from(ErrorKind::NoError));
        for &kind in lane {
            if block_body {
                out.push(u8::from(kind));
            }
            out.extend(std::iter::repeat_n(0, body_len));
        }
    }
    out
}

fn first_error(status: &[ErrorKind]) -> ErrorKind {
    status
        .iter()
        .copied()
        .find(|&kind| kind != ErrorKind::NoError)
        .unwrap_or(ErrorKind::NoError)
}

fn is_internal_diag(raw: u8) -> bool {
    (0x31..=0x3F).contains(&raw)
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
            mac_salt: 0,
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
                | Tag::ReleaseFailsafe
                | Tag::GatewaySetConfig
                | Tag::GatewayReadConfig
                | Tag::ReadUnitInfo
        ) || tag.is_array_forward()
            || is_internal_diag(raw_tag);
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
            Tag::ReadUnitInfo => ok(UnitInfoResponse::new(
                self.unit_id?,
                self.downstream_link,
                self.blocked,
                false,
                self.mac_salt,
            )
            .as_bytes()
            .to_vec()),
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
                if delivery.broadcast {
                    return None;
                }
                self.sync_enabled = false;
                self.blocks.iter_mut().for_each(Block::power_cycle);
                ok(Vec::new())
            }
            Tag::GatewayBumpMacSalt => {
                let (req, _) = BumpMacSaltRequest::read_from_prefix(payload).ok()?;
                if self.unit_id != Some(req.unit_id) {
                    return None;
                }
                self.mac_salt = self.mac_salt.wrapping_add(1);
                self.reboot();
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
        let elapsed_ns = delivery.elapsed_waves * WAVE_NS;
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

    fn broadcast(&mut self, tag: Tag, payload: &[u8]) -> Vec<ErrorKind> {
        self.blocks
            .iter_mut()
            .map(|block| block.handle(tag, payload))
            .collect()
    }

    fn per_lane(
        &mut self,
        tag: Tag,
        header: &[u8],
        lanes: &[u8],
        lane_len: usize,
    ) -> Vec<ErrorKind> {
        self.blocks
            .iter_mut()
            .enumerate()
            .map(|(d, block)| {
                let lane = d / NUM_BLOCKS_PER_LANE;
                let data = &lanes[lane * lane_len..(lane + 1) * lane_len];
                block.handle(tag, &[header, data].concat())
            })
            .collect()
    }

    fn forward(&mut self, tag: Tag, payload: &[u8]) -> Option<Reply> {
        if matches!(
            tag,
            Tag::ArrayWriteFirmwareBuf
                | Tag::ArrayCheckFirmwareBuf
                | Tag::ArrayFlashFirmware
                | Tag::ArrayUpdateFirmware
                | Tag::ArrayCommitFirmwareUpdate
                | Tag::ArrayStorePhaseCorrection
        ) {
            self.sync_enabled = false;
        }
        let status = match self.validate(tag, payload) {
            Ok(status) => status,
            Err(kind) => return err(kind),
        };
        let blocks = status.len();
        let body = match tag {
            Tag::ArrayReadFirmwareVersion => [EMULATOR_FIRMWARE_VERSION; NUM_BLOCKS_PER_UNIT]
                .as_bytes()
                .to_vec(),
            Tag::ArrayEcho => {
                let slot = (1 + payload.len()).min(ARRAY_ECHO_SLOT_MAX);
                let mut echo = vec![u8::from(ErrorKind::NoError)];
                echo.extend_from_slice(payload);
                echo.truncate(slot);
                echo.repeat(blocks)
            }
            Tag::ArrayHeartbeat => {
                let mut out = Vec::new();
                for lane in status.chunks(NUM_BLOCKS_PER_LANE) {
                    out.push(u8::from(ErrorKind::NoError));
                    out.extend(lane.iter().map(|&kind| u8::from(kind)));
                }
                out
            }
            Tag::ArrayReadLastFault => {
                lane_slots(size_of::<ReadLastFaultResponse>(), false, &status)
            }
            Tag::ArrayReadSyncDiag => lane_slots(size_of::<ReadSyncDiagResponse>(), true, &status),
            Tag::ArrayReadRelayDiag => {
                lane_slots(size_of::<ReadRelayDiagResponse>(), true, &status)
            }
            Tag::ArrayReadPhaseCorrection => {
                let mut out = Vec::new();
                for (lane, blocks) in self.blocks.chunks(NUM_BLOCKS_PER_LANE).enumerate() {
                    out.push(u8::from(ErrorKind::NoError));
                    for (d, block) in blocks.iter().enumerate() {
                        out.push(u8::from(status[lane * NUM_BLOCKS_PER_LANE + d]));
                        let table = ReadPhaseCorrectionResponse {
                            phases: *block.phase_correction(),
                        };
                        out.extend_from_slice(table.as_bytes());
                    }
                }
                out
            }
            Tag::ArrayReadDeviceInfo => {
                let mut out = Vec::new();
                for (lane, lane_status) in status.chunks(NUM_BLOCKS_PER_LANE).enumerate() {
                    out.push(u8::from(ErrorKind::NoError));
                    for (d, kind) in lane_status.iter().enumerate() {
                        let block = (lane * NUM_BLOCKS_PER_LANE + d) as u32;
                        let mut uid = [0; ARRAY_UID_LEN];
                        uid[..4].copy_from_slice(&self.index.to_le_bytes());
                        uid[4..].copy_from_slice(&block.to_le_bytes());
                        out.push(u8::from(*kind));
                        out.extend_from_slice(
                            ArrayDeviceInfo::new(EMULATOR_BOOTLOADER_VERSION, uid).as_bytes(),
                        );
                    }
                }
                out
            }
            _ => Vec::new(),
        };
        Some((first_error(&status), body))
    }

    fn validate(&mut self, tag: Tag, payload: &[u8]) -> Result<Vec<ErrorKind>, ErrorKind> {
        let lanes = LANES_PER_UNIT;
        match tag {
            Tag::ArrayEcho if payload.len() > UART_PAYLOAD_SIZE => {
                Err(ErrorKind::InvalidPacketSize)
            }
            Tag::ArrayCheckFirmwareBuf if payload.len() < size_of::<CheckFirmwareBufRequest>() => {
                Err(ErrorKind::InvalidPacketSize)
            }
            Tag::ArrayFlashFirmware if payload.len() < size_of::<FlashFirmwareRequest>() => {
                Err(ErrorKind::InvalidPacketSize)
            }
            Tag::ArrayWritePatternFoci => {
                validate_pattern_foci(payload)?;
                Ok(self.broadcast(tag, payload))
            }
            Tag::ArrayWritePatternPhase
            | Tag::ArrayWritePatternIntensity
            | Tag::ArrayWritePatternPacked => {
                let header_len = size_of::<WritePatternComponentRequest>();
                if payload.len() != header_len + lanes * PATTERN_DATA_SIZE {
                    return Err(ErrorKind::InvalidPacketSize);
                }
                let (header, data) = payload.split_at(header_len);
                Ok(self.per_lane(tag, header, data, PATTERN_DATA_SIZE))
            }
            Tag::ArrayWritePatternFused => {
                let header_len = size_of::<WritePatternFusedRequest>();
                if payload.len() != header_len + lanes * PATTERN_FUSED_LANE_SIZE {
                    return Err(ErrorKind::InvalidPacketSize);
                }
                let (header, data) = payload.split_at(header_len);
                Ok(self.per_lane(tag, header, data, PATTERN_FUSED_LANE_SIZE))
            }
            Tag::ArrayWriteOutputMask => {
                if payload.len() != lanes * OUTPUT_MASK_LANE_SIZE {
                    return Err(ErrorKind::InvalidPacketSize);
                }
                Ok(self.per_lane(tag, &[], payload, OUTPUT_MASK_LANE_SIZE))
            }
            Tag::ArrayWritePhaseCorrection => {
                if payload.len() != lanes * PATTERN_DATA_SIZE {
                    return Err(ErrorKind::InvalidPacketSize);
                }
                Ok(self.per_lane(tag, &[], payload, PATTERN_DATA_SIZE))
            }
            Tag::ArrayConfigFociTransducers => {
                let header_len = size_of::<ConfigFociTransducersRequest>();
                if payload.len() != header_len + lanes * FOCI_TRANSDUCER_TABLE_SIZE {
                    return Err(ErrorKind::InvalidPacketSize);
                }
                let (req, data) = ConfigFociTransducersRequest::read_from_prefix(payload)
                    .map_err(|_| ErrorKind::InvalidPacketSize)?;
                if !(1..=NUM_BLOCKS_PER_LANE as u8).contains(&req.block_id) {
                    return Err(ErrorKind::InvalidBlockId);
                }
                Ok(self
                    .blocks
                    .iter_mut()
                    .enumerate()
                    .filter(|(_, block)| block.block_id() == req.block_id)
                    .map(|(d, block)| {
                        let lane = d / NUM_BLOCKS_PER_LANE;
                        let table = &data[lane * FOCI_TRANSDUCER_TABLE_SIZE..]
                            [..FOCI_TRANSDUCER_TABLE_SIZE];
                        block.handle(tag, table)
                    })
                    .collect())
            }
            Tag::ArrayWriteModulationBuf
            | Tag::ArrayWritePulseWidthBuf
            | Tag::ArrayWriteFirmwareBuf => {
                let (req, data) = WriteBufRequest::read_from_prefix(payload)
                    .map_err(|_| ErrorKind::InvalidPacketSize)?;
                let len = usize::from(req.len.get());
                if len > data.len() {
                    return Err(ErrorKind::InvalidPacketSize);
                }
                if tag == Tag::ArrayWritePulseWidthBuf
                    && req.offset.get() as usize + len > PWE_TABLE_SIZE
                {
                    return Err(ErrorKind::InvalidBufferOffset);
                }
                let prefix = if tag == Tag::ArrayWriteFirmwareBuf {
                    size_of::<WriteFirmwareBufRequest>()
                } else {
                    size_of::<u32>()
                };
                if prefix + len > UART_PAYLOAD_SIZE {
                    return Err(ErrorKind::InvalidPacketSize);
                }
                if tag == Tag::ArrayWriteFirmwareBuf {
                    return Ok(self.broadcast(tag, &[]));
                }
                Ok(self.broadcast(tag, &[req.offset.as_bytes(), &data[..len]].concat()))
            }
            Tag::ArrayClearDiag => {
                let (req, _) = ClearDiagRequest::read_from_prefix(payload)
                    .map_err(|_| ErrorKind::InvalidPacketSize)?;
                if !req.is_valid() {
                    return Err(ErrorKind::InvalidDiagTarget);
                }
                Ok(self.broadcast(tag, payload))
            }
            Tag::ArrayInit => {
                self.set_sync(true);
                Ok(self.broadcast(tag, payload))
            }
            Tag::ArrayCheckFirmwareBuf
            | Tag::ArrayFlashFirmware
            | Tag::ArrayUpdateFirmware
            | Tag::ArrayCommitFirmwareUpdate
            | Tag::ArrayStorePhaseCorrection => Ok(self.broadcast(tag, payload)),
            Tag::ArrayEcho
            | Tag::ArrayReadFirmwareVersion
            | Tag::ArrayHeartbeat
            | Tag::ArrayReadLastFault
            | Tag::ArrayReadSyncDiag
            | Tag::ArrayReadRelayDiag
            | Tag::ArrayReadPhaseCorrection
            | Tag::ArrayReadDeviceInfo
            | Tag::ArrayRestorePhaseCorrection
            | Tag::ArrayClear
            | Tag::ArrayRealign
            | Tag::ArrayConfigPattern
            | Tag::ArrayChangePatternBank
            | Tag::ArrayConfigFociPattern
            | Tag::ArrayConfigModulation
            | Tag::ArrayChangeModulationBank
            | Tag::ArrayConfigSilencer => Ok(self.broadcast(tag, payload)),
            _ => Err(ErrorKind::NotSupportedTag),
        }
    }
}

fn validate_pattern_foci(payload: &[u8]) -> Result<(), ErrorKind> {
    let (req, foci) =
        WritePatternFociRequest::try_read_from_prefix(payload).map_err(|e| match e {
            zerocopy::TryReadError::Validity(_) => ErrorKind::InvalidBank,
            _ => ErrorKind::InvalidPacketSize,
        })?;
    if req.count == 0
        || req
            .index
            .get()
            .checked_add(u16::from(req.count))
            .is_none_or(|end| end > PATTERN_MAX_SAMPLES)
    {
        return Err(ErrorKind::InvalidSampleIndex);
    }
    let per_step = size_of::<FocusWord>() * usize::from(req.count);
    let num_foci = foci.len() / per_step;
    if !foci.len().is_multiple_of(per_step) || num_foci == 0 {
        return Err(ErrorKind::InvalidPacketSize);
    }
    if num_foci > usize::from(MAX_FOCI) {
        return Err(ErrorKind::InvalidFociCount);
    }
    if size_of::<WritePatternFociRequest>() + foci.len() > UART_PAYLOAD_SIZE {
        return Err(ErrorKind::InvalidPacketSize);
    }
    Ok(())
}
