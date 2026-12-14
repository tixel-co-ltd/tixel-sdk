use tixel_protocol::{
    ARRAY_ECHO_SLOT_MAX, ARRAY_UID_LEN, ArrayDeviceInfo, CheckFirmwareBufRequest, ClearDiagRequest,
    ConfigFociTransducersRequest, ErrorKind, FOCI_TRANSDUCER_TABLE_SIZE, FlashFirmwareRequest,
    FocusWord, LANES_PER_UNIT, MAX_FOCI, NUM_BLOCKS_PER_LANE, OUTPUT_MASK_LANE_SIZE,
    PATTERN_DATA_SIZE, PATTERN_FUSED_LANE_SIZE, PATTERN_MAX_SAMPLES, PWE_TABLE_SIZE,
    ReadLastFaultResponse, ReadPhaseCorrectionResponse, ReadRelayDiagResponse,
    ReadSyncDiagResponse, Tag, WriteBufRequest, WriteFirmwareBufRequest,
    WritePatternComponentRequest, WritePatternFociRequest, WritePatternFusedRequest,
};
use zerocopy::{FromBytes, IntoBytes};

use super::{
    EMULATOR_BOOTLOADER_VERSION, EMULATOR_FIRMWARE_VERSION, NUM_BLOCKS_PER_UNIT, Reply, Unit, err,
};
use crate::block::command::parse;

const UART_PAYLOAD_SIZE: usize = 144;

impl Unit {
    pub(super) fn forward(&mut self, tag: Tag, payload: &[u8]) -> Option<Reply> {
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
        let status = match self.deliver_to_blocks(tag, payload) {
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
            Tag::ArrayHeartbeat => lane_slots(&status, true, |_| Vec::new()),
            Tag::ArrayReadLastFault => lane_slots(&status, false, |_| {
                vec![0; size_of::<ReadLastFaultResponse>()]
            }),
            Tag::ArrayReadSyncDiag => lane_slots(&status, true, |_| {
                vec![0; size_of::<ReadSyncDiagResponse>()]
            }),
            Tag::ArrayReadRelayDiag => lane_slots(&status, true, |_| {
                vec![0; size_of::<ReadRelayDiagResponse>()]
            }),
            Tag::ArrayReadPhaseCorrection => lane_slots(&status, true, |d| {
                ReadPhaseCorrectionResponse {
                    phases: *self.blocks[d].phase_correction(),
                }
                .as_bytes()
                .to_vec()
            }),
            Tag::ArrayReadDeviceInfo => lane_slots(&status, true, |d| {
                let mut uid = [0; ARRAY_UID_LEN];
                uid[..4].copy_from_slice(&self.index.to_le_bytes());
                uid[4..].copy_from_slice(&(d as u32).to_le_bytes());
                ArrayDeviceInfo::new(EMULATOR_BOOTLOADER_VERSION, uid)
                    .as_bytes()
                    .to_vec()
            }),
            _ => Vec::new(),
        };
        Some((
            status
                .iter()
                .copied()
                .find(|&kind| kind != ErrorKind::NoError)
                .unwrap_or(ErrorKind::NoError),
            body,
        ))
    }

    fn deliver_to_blocks(&mut self, tag: Tag, payload: &[u8]) -> Result<Vec<ErrorKind>, ErrorKind> {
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
                Ok(self.on_every_block(tag, payload))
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
                    return Ok(self.on_every_block(tag, &[]));
                }
                Ok(self.on_every_block(tag, &[req.offset.as_bytes(), &data[..len]].concat()))
            }
            Tag::ArrayClearDiag => {
                let (req, _) = ClearDiagRequest::read_from_prefix(payload)
                    .map_err(|_| ErrorKind::InvalidPacketSize)?;
                if !req.is_valid() {
                    return Err(ErrorKind::InvalidDiagTarget);
                }
                Ok(self.on_every_block(tag, payload))
            }
            Tag::ArrayInit => {
                self.set_sync(true);
                Ok(self.on_every_block(tag, payload))
            }
            Tag::ArrayCheckFirmwareBuf
            | Tag::ArrayFlashFirmware
            | Tag::ArrayUpdateFirmware
            | Tag::ArrayCommitFirmwareUpdate
            | Tag::ArrayStorePhaseCorrection => Ok(self.on_every_block(tag, payload)),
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
            | Tag::ArrayConfigSilencer => Ok(self.on_every_block(tag, payload)),
            _ => Err(ErrorKind::NotSupportedTag),
        }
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

    fn on_every_block(&mut self, tag: Tag, payload: &[u8]) -> Vec<ErrorKind> {
        self.blocks
            .iter_mut()
            .map(|block| block.handle(tag, payload))
            .collect()
    }
}

fn validate_pattern_foci(payload: &[u8]) -> Result<(), ErrorKind> {
    let (req, foci) = parse::<WritePatternFociRequest>(payload)?;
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

fn lane_slots(status: &[ErrorKind], with_kind: bool, body: impl Fn(usize) -> Vec<u8>) -> Vec<u8> {
    let mut out = Vec::new();
    for (lane, lane_status) in status.chunks(NUM_BLOCKS_PER_LANE).enumerate() {
        out.push(u8::from(ErrorKind::NoError));
        for (d, &kind) in lane_status.iter().enumerate() {
            if with_kind {
                out.push(u8::from(kind));
            }
            out.extend(body(lane * NUM_BLOCKS_PER_LANE + d));
        }
    }
    out
}
