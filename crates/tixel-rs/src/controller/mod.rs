mod inflight;
pub(crate) mod open;
mod response;

pub use inflight::{DeviceStats, InflightFrames};
pub use open::{InitError, UnitEntry};
pub use response::Response;

use alloc::{vec, vec::Vec};
use core::future::Future;
use core::pin::pin;
use core::sync::atomic::{AtomicU16, Ordering};
use core::task::Poll;
use core::time::Duration;

use bytes::{BufMut, Bytes, BytesMut};
use tixel_protocol::DeviceInfoResponse;
use tixel_rs_core::geometry::Geometry;
use tixel_rs_core::protocol::{
    ARRAY_PIPELINE_WINDOW, ErrorKind, FirmwareVersion, MAX_PAYLOAD_SIZE, Tag, TixelHeader,
};
use zerocopy::FromBytes;

use crate::commands::{Clear, Command, ConfigureFociGeometry, Distribution, ReleaseFailsafe};
use crate::datagram::{Datagram, Frame, Frames};
use crate::device_info::{DeviceInfo, SerialNumber};
use crate::error::{Error, PayloadError, convert_hal};
use crate::instruction::{
    self, FirmwareConfig, Instruction, LaneHeartbeat, Response as InstructionResponse, RxFrame,
    SyncState, SyncStatus, check_response_error,
};
use crate::lock::Lock;
use crate::transport::Transport;
#[cfg(feature = "std")]
use crate::udp::TokioUdpTransport;
use crate::udp::{Channel, RECV_BUFFER_BYTES, TransportOption, build_frame};

use inflight::{Collected, ROUND_TTL, Rounds, earlier};

const ENABLE_POLL_INTERVAL: Duration = Duration::from_millis(100);
const LOCK_POLL_INTERVAL: Duration = Duration::from_millis(100);
const ENABLE_LAND_TIMEOUT: Duration = Duration::from_millis(2_000);
const ENABLE_EDGE_SPREAD_LIMIT: Duration = Duration::from_millis(500);
const ENABLE_AT_BUSY_BACKOFF: Duration = Duration::from_millis(20);
const ENABLE_AT_ATTEMPTS: usize = 3;
const NO_DEADLINE: Duration = Duration::ZERO;

#[derive(Debug, thiserror::Error)]
enum Misalignment {
    #[error("device {device} did not start its output within the enable window")]
    EnableMissed { device: usize },
    #[error("device {device} started its output {periods} carrier period(s) late")]
    Late { device: usize, periods: u8 },
    #[error("devices started their output on different PPS edges ({spread_ms} ms apart)")]
    EdgeSpread { spread_ms: u128 },
}

fn merge_firmware_versions(
    gateway: Vec<FirmwareVersion>,
    arrays: &[Vec<FirmwareVersion>],
) -> Result<Vec<FirmwareVersion>, Error> {
    gateway
        .into_iter()
        .zip(arrays)
        .enumerate()
        .map(|(device, (version, arrays))| {
            if arrays.iter().all(|&a| a == version) {
                Ok(version)
            } else {
                Err(Error::FirmwareVersionMismatch { device })
            }
        })
        .collect()
}

fn merge_device_info(
    gateway: Vec<DeviceInfoResponse>,
    arrays: &[Vec<instruction::LaneDeviceInfo>],
) -> Result<Vec<DeviceInfo>, Error> {
    gateway
        .into_iter()
        .zip(arrays)
        .enumerate()
        .map(|(device, (gateway, lanes))| {
            if let Some(kind) = lanes
                .iter()
                .map(|lane| lane.status())
                .find(|status| status.is_uart_error())
            {
                return Err(Error::device(device, kind));
            }
            let blocks =
                lanes
                    .iter()
                    .flat_map(|lane| &lane.blocks)
                    .map(|block| match block.status() {
                        Some(ErrorKind::NoError) => block.body.bootloader_version(),
                        _ => FirmwareVersion::UNKNOWN,
                    });
            let bootloader_version = core::iter::once(gateway.bootloader_version)
                .chain(blocks)
                .map(|v| (v != FirmwareVersion::UNKNOWN).then_some(v))
                .collect::<Option<Vec<_>>>()
                .and_then(|versions| versions.into_iter().min());
            Ok(DeviceInfo {
                serial_number: SerialNumber(gateway.uid),
                bootloader_version,
            })
        })
        .collect()
}

fn device_health(device: usize, lanes: &[LaneHeartbeat]) -> Result<(), Error> {
    let kind = lanes
        .iter()
        .map(|lane| lane.status)
        .find(|status| status.is_uart_error())
        .or_else(|| {
            lanes
                .iter()
                .flat_map(|lane| lane.blocks)
                .find(|&k| k != ErrorKind::NoError)
        });
    kind.map_or(Ok(()), |kind| Err(Error::device(device, kind)))
}

#[cfg(feature = "std")]
pub struct Controller<T: Transport = TokioUdpTransport> {
    geometry: Geometry,
    channel: Channel<T>,
    units: Vec<UnitEntry>,
    msg_id: AtomicU16,
    rounds: Lock<Rounds<T>>,
}

#[cfg(not(feature = "std"))]
pub struct Controller<T: Transport> {
    geometry: Geometry,
    channel: Channel<T>,
    units: Vec<UnitEntry>,
    msg_id: AtomicU16,
    rounds: Lock<Rounds<T>>,
}

#[derive(Clone, Copy)]
enum Payloads<'a> {
    Broadcast(&'a [u8]),
    PerUnit(&'a [Datagram]),
    Unit(usize, &'a [u8]),
}

struct Release<'a, T: Transport> {
    controller: &'a Controller<T>,
    msg_id: u16,
}

impl<T: Transport> Drop for Release<'_, T> {
    fn drop(&mut self) {
        let expires_at = T::after(self.controller.channel.transport().now(), ROUND_TTL);
        self.controller
            .rounds
            .lock()
            .release(self.msg_id, expires_at);
    }
}

struct Abandon<'a, T: Transport> {
    controller: &'a Controller<T>,
    msg_id: Option<u16>,
    transmitted: bool,
}

impl<T: Transport> Drop for Abandon<'_, T> {
    fn drop(&mut self) {
        let Some(msg_id) = self.msg_id else {
            return;
        };
        if self.transmitted {
            drop(Release {
                controller: self.controller,
                msg_id,
            });
        } else {
            self.controller.rounds.lock().abandon(msg_id);
        }
    }
}

#[cfg(feature = "std")]
impl Controller<TokioUdpTransport> {
    pub async fn open(geometry: &Geometry, option: &TransportOption) -> Result<Self, Error> {
        let transport = crate::udp::resolve(option).await?;
        Self::open_with(geometry, transport, option).await
    }
}

impl<T: Transport> Controller<T> {
    pub async fn open_with(
        geometry: &Geometry,
        transport: T,
        option: &TransportOption,
    ) -> Result<Self, Error> {
        let channel = Channel::new(transport);
        let (units, msg_id) = open::open(&channel, geometry.num_devices()).await?;
        let controller = Self {
            geometry: geometry.clone(),
            rounds: Lock::new(Rounds::new(units.len())),
            channel,
            units,
            msg_id: AtomicU16::new(msg_id),
        };
        if option.init_on_open {
            controller.wait_locked().await?;
            controller
                .request(instruction::ArrayInit, NO_DEADLINE)
                .await?;
            controller.send(Clear).await?;
            controller.send(ReleaseFailsafe).await?;
        }
        Ok(controller)
    }

    #[must_use]
    pub fn geometry(&self) -> &Geometry {
        &self.geometry
    }

    pub async fn configure_foci_geometry(&self) -> Result<(), Error> {
        self.send(ConfigureFociGeometry).await
    }

    #[must_use]
    pub fn stats(&self) -> Vec<DeviceStats> {
        if let Err(e) = self.drain() {
            tracing::warn!("failed to drain replies before reading stats: {e}");
        }
        self.rounds.lock().stats()
    }

    #[must_use]
    pub fn num_devices(&self) -> usize {
        self.geometry.num_devices()
    }

    #[doc(hidden)]
    #[must_use]
    pub fn units(&self) -> &[UnitEntry] {
        &self.units
    }

    pub fn send<C: Command>(
        &self,
        cmd: C,
    ) -> impl Future<Output = Result<(), Error>> + use<'_, C, T> {
        let frames = Frames::encode(&self.geometry, cmd);
        async move { self.send_frames(&frames?).await }
    }

    pub async fn send_frames(&self, frames: &Frames) -> Result<(), Error> {
        for frame in frames {
            let msg_id = self.send_frame(frame).await?;
            self.collect(msg_id).await?.check()?;
        }
        Ok(())
    }

    pub async fn send_frames_streaming(&self, frames: &Frames) -> Result<(), Error> {
        let mut inflight = InflightFrames::default();
        let sent = async {
            for frame in frames {
                let keep = if frame_tag(frame) == Tag::ArrayRealign {
                    0
                } else {
                    ARRAY_PIPELINE_WINDOW - 1
                };
                while inflight.len() > keep {
                    inflight
                        .collect_oldest(self)
                        .await?
                        .expect("inflight is not empty")
                        .check()?;
                }
                inflight.push(self.send_frame(frame).await?);
            }
            Ok(())
        }
        .await;
        let mut first_error = sent.err();
        while let Some(oldest) = inflight.collect_oldest(self).await.transpose() {
            if let Err(e) = oldest.and_then(|r| r.check()) {
                first_error.get_or_insert(e);
            }
        }
        first_error.map_or(Ok(()), Err)
    }

    pub async fn send_frame(&self, frame: Frame<'_>) -> Result<u16, Error> {
        let tag = frame_tag(frame);
        let payloads = match frame.distribution() {
            Distribution::Broadcast => Payloads::Broadcast(frame.datagrams()[0].payload()),
            Distribution::PerDevice => Payloads::PerUnit(frame.datagrams()),
        };
        if tag == Tag::ArrayRealign {
            self.synchronize().await?;
            return self
                .start_round(Tag::Echo, Payloads::Broadcast(&[]), true, NO_DEADLINE)
                .await;
        }
        self.start_round(tag, payloads, true, NO_DEADLINE).await
    }

    pub async fn collect(&self, msg_id: u16) -> Result<Response, Error> {
        let replies = self.collect_round(msg_id, NO_DEADLINE).await?;
        Ok(Response {
            results: replies
                .iter()
                .map(|(unit, frame)| check_response_error(frame).map_err(|e| convert_hal(*unit, e)))
                .collect(),
        })
    }

    pub async fn read_firmware_version(&self) -> Result<Vec<FirmwareVersion>, Error> {
        let gateway = self
            .request(instruction::ReadFirmwareVersion, NO_DEADLINE)
            .await?;
        let arrays = self
            .request(instruction::ArrayReadFirmwareVersion, NO_DEADLINE)
            .await?;
        merge_firmware_versions(gateway, &arrays)
    }

    pub async fn read_device_info(&self) -> Result<Vec<DeviceInfo>, Error> {
        let mut gateway = Vec::with_capacity(self.units.len());
        for unit in 0..self.units.len() {
            gateway.push(
                self.request_to(unit, instruction::ReadDeviceInfo, NO_DEADLINE)
                    .await?,
            );
        }
        let arrays = self
            .request(instruction::ArrayReadDeviceInfo, NO_DEADLINE)
            .await?;
        merge_device_info(gateway, &arrays)
    }

    pub async fn heartbeat(&self) -> Result<Vec<Result<(), Error>>, Error> {
        Ok(self
            .request(instruction::ArrayHeartbeat, NO_DEADLINE)
            .await?
            .iter()
            .enumerate()
            .map(|(device, lanes)| device_health(device, lanes))
            .collect())
    }

    pub async fn set_sync_enabled(&self, enabled: bool) -> Result<(), Error> {
        self.request(instruction::EnableSync { enabled }, NO_DEADLINE)
            .await
            .map(|_| ())
    }

    pub async fn read_sync_status(&self) -> Result<Vec<SyncStatus>, Error> {
        self.request(instruction::ReadSyncStatus, NO_DEADLINE).await
    }

    pub async fn set_sync_enabled_at(&self, seconds: u64) -> Result<(), Error> {
        for attempt in 1..=ENABLE_AT_ATTEMPTS {
            let result = self
                .request(instruction::EnableSyncAt { seconds }, NO_DEADLINE)
                .await;
            match result {
                Err(Error::DeviceError {
                    kind: crate::ErrorKind::Busy,
                    ..
                }) if attempt < ENABLE_AT_ATTEMPTS => {
                    self.channel.transport().sleep(ENABLE_AT_BUSY_BACKOFF).await;
                }
                other => return other.map(|_| ()),
            }
        }
        unreachable!("the last attempt returns")
    }

    pub async fn store_phase_correction(&self) -> Result<(), Error> {
        let stored = self
            .request(instruction::ArrayStorePhaseCorrection, NO_DEADLINE)
            .await
            .map(|_| ());
        stored.and(self.synchronize().await)
    }

    pub async fn restore_phase_correction(&self) -> Result<(), Error> {
        self.request(instruction::ArrayRestorePhaseCorrection, NO_DEADLINE)
            .await
            .map(|_| ())
    }

    pub async fn reboot(self) -> Result<(), Error> {
        for unit in (0..self.units.len()).rev() {
            self.request_to(unit, instruction::GatewayReboot, NO_DEADLINE)
                .await?;
        }
        Ok(())
    }

    pub async fn set_config(&self, config: FirmwareConfig) -> Result<(), Error> {
        self.request(instruction::GatewaySetConfig(config), NO_DEADLINE)
            .await
            .map(|_| ())
    }

    pub async fn read_config(&self) -> Result<Vec<FirmwareConfig>, Error> {
        self.request(instruction::GatewayReadConfig, NO_DEADLINE)
            .await
    }

    async fn wait_locked(&self) -> Result<(), Error> {
        let mut logged = false;
        while let Some(unit) = self
            .read_sync_status()
            .await?
            .iter()
            .position(|s| s.state != SyncState::Locked)
        {
            if !logged {
                tracing::info!(
                    device = unit,
                    "waiting for the devices to lock their clocks"
                );
                logged = true;
            }
            self.channel.transport().sleep(LOCK_POLL_INTERVAL).await;
        }
        Ok(())
    }

    async fn synchronize(&self) -> Result<(), Error> {
        loop {
            self.wait_locked().await?;
            match self.realign_once().await? {
                None => return Ok(()),
                Some(failure) => tracing::warn!("retrying synchronize: {failure}"),
            }
        }
    }

    async fn realign_once(&self) -> Result<Option<Misalignment>, Error> {
        self.set_sync_enabled(false).await?;
        self.request(instruction::ArrayRealign, NO_DEADLINE).await?;
        let before = self.read_sync_status().await?;
        self.set_sync_enabled(true).await?;
        let (landed, status) = self.await_sync_enable(&before).await?;
        if let Some(unit) = landed.iter().position(Option::is_none) {
            return Ok(Some(Misalignment::EnableMissed { device: unit }));
        }
        if let Some((unit, periods)) = status.iter().enumerate().find_map(|(unit, s)| {
            (s.enable_late_periods != 0).then_some((unit, s.enable_late_periods))
        }) {
            return Ok(Some(Misalignment::Late {
                device: unit,
                periods,
            }));
        }
        let spread_ns = match (landed.iter().flatten().min(), landed.iter().flatten().max()) {
            (Some(first), Some(last)) => last - first,
            _ => 0,
        };
        if spread_ns > ENABLE_EDGE_SPREAD_LIMIT.as_nanos() as i128 {
            return Ok(Some(Misalignment::EdgeSpread {
                spread_ms: (spread_ns / 1_000_000) as u128,
            }));
        }
        Ok(None)
    }

    async fn await_sync_enable(
        &self,
        before: &[SyncStatus],
    ) -> Result<(Vec<Option<i128>>, Vec<SyncStatus>), Error> {
        let transport = self.channel.transport();
        let started = transport.now();
        let deadline = T::after(started, ENABLE_LAND_TIMEOUT);
        let mut landed = vec![None; before.len()];
        loop {
            transport.sleep(ENABLE_POLL_INTERVAL).await;
            let polled_at = T::signed_nanos_between(started, transport.now());
            let status = self.read_sync_status().await?;
            for (unit, s) in status.iter().enumerate() {
                if landed[unit].is_none() && s.enable_seq != before[unit].enable_seq {
                    landed[unit] = Some(polled_at);
                }
            }
            if landed.iter().all(Option::is_some) || self.is_due(deadline) {
                return Ok((landed, status));
            }
        }
    }

    #[doc(hidden)]
    pub async fn request<I: Instruction>(
        &self,
        instruction: I,
        timeout: Duration,
    ) -> Result<Vec<<I::Response as InstructionResponse>::Output>, Error> {
        let payload = serialize(&instruction);
        let msg_id = self
            .start_round(I::tag(), Payloads::Broadcast(&payload), true, timeout)
            .await?;
        self.collect_round(msg_id, timeout)
            .await?
            .into_iter()
            .map(|(unit, frame)| {
                instruction
                    .create_response()
                    .deserialize(frame)
                    .map_err(|e| convert_hal(unit, e))
            })
            .collect()
    }

    #[doc(hidden)]
    pub async fn request_to<I: Instruction>(
        &self,
        unit: usize,
        instruction: I,
        timeout: Duration,
    ) -> Result<<I::Response as InstructionResponse>::Output, Error> {
        let payload = serialize(&instruction);
        let msg_id = self
            .start_round(I::tag(), Payloads::Unit(unit, &payload), true, timeout)
            .await?;
        let (_, frame) = self
            .collect_round(msg_id, timeout)
            .await?
            .pop()
            .ok_or(Error::Timeout)?;
        instruction
            .create_response()
            .deserialize(frame)
            .map_err(|e| convert_hal(unit, e))
    }

    #[doc(hidden)]
    pub async fn dispatch<I: Instruction>(&self, instruction: I) -> Result<u16, Error> {
        let payload = serialize(&instruction);
        self.start_round(I::tag(), Payloads::Broadcast(&payload), false, NO_DEADLINE)
            .await
    }

    fn is_due(&self, deadline: T::Instant) -> bool {
        T::signed_nanos_between(deadline, self.channel.transport().now()) >= 0
    }

    async fn start_round(
        &self,
        tag: Tag,
        payloads: Payloads<'_>,
        keep: bool,
        timeout: Duration,
    ) -> Result<u16, Error> {
        let len = match payloads {
            Payloads::Broadcast(payload) | Payloads::Unit(_, payload) => payload.len(),
            Payloads::PerUnit(datagrams) => datagrams
                .iter()
                .map(|d| d.payload().len())
                .max()
                .unwrap_or(0),
        };
        if len > MAX_PAYLOAD_SIZE {
            return Err(PayloadError::PayloadTooLarge { len }.into());
        }
        let units: Vec<usize> = match payloads {
            Payloads::Unit(unit, _) if unit >= self.units.len() => {
                return Err(Error::InvalidDeviceIndex(unit));
            }
            Payloads::Unit(unit, _) => vec![unit],
            Payloads::Broadcast(_) | Payloads::PerUnit(_) => (0..self.units.len()).collect(),
        };
        let windowed = tag.is_array_forward();
        let exclusive = tag.is_exclusive();
        let open = |rounds: &mut Rounds<T>| {
            if (windowed || exclusive) && !rounds.has_room(exclusive) {
                return None;
            }
            let msg_id = loop {
                let msg_id = self.msg_id.fetch_add(1, Ordering::Relaxed);
                if !rounds.is_open(msg_id) {
                    break msg_id;
                }
            };
            if windowed || keep {
                let expires_at = Some(T::after(
                    self.channel.transport().now(),
                    timeout.max(ROUND_TTL),
                ));
                rounds.open(msg_id, units.clone(), windowed, keep, expires_at);
            }
            Some(msg_id)
        };
        let msg_id = match self.wait_until(None, open).await? {
            Some(msg_id) => msg_id,
            None => unreachable!("waiting without a deadline only ends with a msg_id"),
        };
        let mut abandon = Abandon {
            controller: self,
            msg_id: Some(msg_id),
            transmitted: false,
        };
        self.transmit(msg_id, tag, payloads, &mut abandon.transmitted)
            .await?;
        abandon.msg_id = None;
        Ok(msg_id)
    }

    async fn transmit(
        &self,
        msg_id: u16,
        tag: Tag,
        payloads: Payloads<'_>,
        transmitted: &mut bool,
    ) -> Result<(), Error> {
        let frame = |payload: &[u8]| build_frame(msg_id, tag, |buf| buf.put_slice(payload));
        match payloads {
            Payloads::Broadcast(payload) => {
                self.channel
                    .send(self.channel.all_nodes(), &frame(payload))
                    .await?;
            }
            Payloads::Unit(unit, payload) => {
                self.channel
                    .send(
                        self.channel.unicast_dst(self.units[unit].addr),
                        &frame(payload),
                    )
                    .await?;
            }
            Payloads::PerUnit(datagrams) => {
                for (entry, datagram) in self.units.iter().zip(datagrams) {
                    let frame = build_frame(msg_id, datagram.tag, |buf| {
                        buf.put_slice(datagram.payload());
                    });
                    self.channel
                        .send(self.channel.unicast_dst(entry.addr), &frame)
                        .await?;
                    *transmitted = true;
                }
            }
        }
        Ok(())
    }

    async fn collect_round(
        &self,
        msg_id: u16,
        timeout: Duration,
    ) -> Result<Vec<(usize, RxFrame)>, Error> {
        let _release = Release {
            controller: self,
            msg_id,
        };
        if timeout.is_zero() {
            self.rounds.lock().hold(msg_id);
        }
        let deadline =
            (!timeout.is_zero()).then(|| T::after(self.channel.transport().now(), timeout));
        let collected = self
            .wait_until(deadline, |rounds| match rounds.take(msg_id) {
                Collected::Pending => None,
                Collected::Done(replies) => Some(Ok(replies)),
                Collected::Lost => Some(Err(Error::Timeout)),
            })
            .await?;
        collected.unwrap_or(Err(Error::Timeout))
    }

    fn drain(&self) -> Result<(), Error> {
        let mut buf = [0; RECV_BUFFER_BYTES];
        let mut rounds = self.rounds.lock();
        while let Some((len, src)) = self.channel.try_recv(&mut buf)? {
            let Some(unit) = self.units.iter().position(|entry| entry.addr == src) else {
                continue;
            };
            let Ok((header, payload)) = TixelHeader::read_from_prefix(&buf[..len]) else {
                continue;
            };
            rounds.record(unit, &header, || RxFrame {
                src_addr: src,
                header,
                payload: Bytes::copy_from_slice(payload),
            });
        }
        rounds.expire(self.channel.transport().now());
        Ok(())
    }

    async fn wait_until<R>(
        &self,
        deadline: Option<T::Instant>,
        mut ready: impl FnMut(&mut Rounds<T>) -> Option<R>,
    ) -> Result<Option<R>, Error> {
        loop {
            self.drain()?;
            let wake_at = {
                let mut rounds = self.rounds.lock();
                if let Some(r) = ready(&mut rounds) {
                    return Ok(Some(r));
                }
                if deadline.is_some_and(|deadline| self.is_due(deadline)) {
                    return Ok(None);
                }
                match (deadline, rounds.next_expiry()) {
                    (Some(a), Some(b)) => Some(earlier::<T>(a, b)),
                    (a, b) => a.or(b),
                }
            };
            let mut readable = pin!(self.channel.readable_until(wake_at));
            if let Poll::Ready(result) =
                core::future::poll_fn(|cx| Poll::Ready(readable.as_mut().poll(cx))).await
            {
                result?;
                continue;
            }
            self.drain()?;
            if let Some(r) = ready(&mut self.rounds.lock()) {
                return Ok(Some(r));
            }
            readable.await?;
        }
    }
}

fn frame_tag(frame: Frame<'_>) -> Tag {
    match frame.distribution() {
        Distribution::Broadcast => frame.datagrams()[0].tag,
        Distribution::PerDevice => frame
            .datagrams()
            .iter()
            .map(|d| d.tag)
            .max_by_key(|tag| (tag.is_exclusive(), tag.is_array_forward()))
            .unwrap_or(Tag::Echo),
    }
}

fn serialize<I: Instruction>(instruction: &I) -> BytesMut {
    let mut payload = BytesMut::new();
    instruction.serialize(&mut payload);
    payload
}

#[cfg(test)]
mod tests {
    use bytes::Bytes;
    use tixel_rs_core::protocol::ARRAY_PIPELINE_WINDOW;

    use crate::instruction::{ArrayHeartbeat, ArrayInit, Echo};
    use crate::test_support::open_chain;
    use tixel_protocol::{LANES_PER_UNIT, NUM_BLOCKS_PER_LANE};
    use zerocopy::FromZeros;

    use super::*;

    const TIMEOUT: Duration = Duration::from_millis(100);

    fn lanes(
        version: impl Fn(usize) -> (ErrorKind, FirmwareVersion),
    ) -> Vec<instruction::LaneDeviceInfo> {
        (0..LANES_PER_UNIT)
            .map(|lane| {
                let mut slot = instruction::LaneDeviceInfo::new_zeroed();
                slot.set_status(ErrorKind::NoError);
                for (dev, block) in slot.blocks.iter_mut().enumerate() {
                    let (status, v) = version(lane * NUM_BLOCKS_PER_LANE + dev);
                    block.set_status(status);
                    block.body = tixel_protocol::ArrayDeviceInfo::new(v, [dev as u8; 8]);
                }
                slot
            })
            .collect()
    }

    fn gateway(v: FirmwareVersion) -> DeviceInfoResponse {
        DeviceInfoResponse {
            bootloader_version: v,
            uid: [0xAB; 12],
        }
    }

    #[test]
    fn a_device_reports_its_oldest_bootloader_and_the_gateway_uid_as_serial() {
        let old = FirmwareVersion::new(0, 1, 0);
        let new = FirmwareVersion::new(0, 2, 0);
        let merged = merge_device_info(
            vec![gateway(new)],
            &[lanes(|i| {
                (ErrorKind::NoError, if i == 13 { old } else { new })
            })],
        )
        .unwrap();
        assert_eq!(merged[0].bootloader_version, Some(old));
        assert_eq!(merged[0].serial_number, SerialNumber([0xAB; 12]));
        assert_eq!(
            merged[0].serial_number.to_string(),
            "abababababababababababab"
        );
    }

    #[test]
    fn a_device_with_any_unversioned_bootloader_reports_none() {
        let v = FirmwareVersion::new(0, 1, 0);
        for (gw, array) in [
            (FirmwareVersion::UNKNOWN, (ErrorKind::NoError, v)),
            (v, (ErrorKind::NoError, FirmwareVersion::UNKNOWN)),
            (v, (ErrorKind::UnknownCommand, v)),
        ] {
            let merged = merge_device_info(vec![gateway(gw)], &[lanes(|_| array)]).unwrap();
            assert_eq!(merged[0].bootloader_version, None);
        }
    }

    #[test]
    fn a_lane_transport_error_fails_the_device() {
        let v = FirmwareVersion::new(0, 1, 0);
        let mut array = lanes(|_| (ErrorKind::NoError, v));
        array[2].set_status(ErrorKind::UartTimeout);
        assert!(matches!(
            merge_device_info(
                vec![gateway(v), gateway(v)],
                &[lanes(|_| (ErrorKind::NoError, v)), array]
            ),
            Err(Error::DeviceError { device: 1, .. })
        ));
    }

    #[test]
    fn a_device_reports_one_version_only_when_all_its_firmware_agrees() {
        let v1 = FirmwareVersion::new(0, 1, 0);
        let v2 = FirmwareVersion::new(0, 1, 1);

        let merged = merge_firmware_versions(vec![v1, v2], &[vec![v1; 20], vec![v2; 20]]).unwrap();
        assert_eq!(merged, vec![v1, v2]);

        let mut stale = vec![v2; 20];
        stale[7] = v1;
        assert!(matches!(
            merge_firmware_versions(vec![v1, v2], &[vec![v1; 20], stale]),
            Err(Error::FirmwareVersionMismatch { device: 1 })
        ));
        assert!(matches!(
            merge_firmware_versions(vec![v1], &[vec![v2; 20]]),
            Err(Error::FirmwareVersionMismatch { device: 0 })
        ));
    }

    #[test]
    fn block_health_reports_lane_errors_before_block_errors() {
        let healthy = LaneHeartbeat {
            status: ErrorKind::NoError,
            blocks: [ErrorKind::NoError; 5],
        };
        assert!(device_health(0, &vec![healthy.clone(); 4]).is_ok());

        let mut block_fault = healthy.clone();
        block_fault.status = ErrorKind::NotInitialized;
        block_fault.blocks[3] = ErrorKind::NotInitialized;
        let lane_fault = LaneHeartbeat {
            status: ErrorKind::UartTimeout,
            blocks: [ErrorKind::NoError; 5],
        };
        assert!(matches!(
            device_health(
                2,
                &[
                    healthy.clone(),
                    block_fault.clone(),
                    healthy.clone(),
                    healthy.clone()
                ]
            ),
            Err(Error::DeviceError {
                device: 2,
                kind: crate::ErrorKind::NotInitialized,
                ..
            })
        ));
        assert!(matches!(
            device_health(
                1,
                &[healthy.clone(), block_fault, lane_fault, healthy.clone()]
            ),
            Err(Error::DeviceError {
                device: 1,
                kind: crate::ErrorKind::InternalFault,
                ..
            })
        ));
    }

    #[tokio::test]
    async fn a_request_returns_one_output_per_unit_in_unit_order() {
        let (controller, _) = open_chain(3).await;

        let echoed = controller
            .request(Echo::new(Bytes::from_static(&[1, 2, 3])), TIMEOUT)
            .await
            .unwrap();

        assert_eq!(echoed, vec![Bytes::from_static(&[1, 2, 3]); 3]);
        assert_eq!(controller.units()[2].unit_id, 2);
    }

    #[tokio::test]
    async fn a_silent_unit_times_the_request_out_at_its_deadline() {
        let (controller, chain) = open_chain(2).await;
        chain.borrow_mut().silent[1] = true;
        let sent_at = chain.borrow().now_ns;

        let result = controller
            .request(Echo::new(Bytes::from_static(&[1])), TIMEOUT)
            .await;

        assert!(matches!(result, Err(Error::Timeout)));
        assert_eq!(chain.borrow().now_ns - sent_at, TIMEOUT.as_nanos() as u64);
    }

    #[tokio::test]
    async fn a_device_error_names_the_unit_that_returned_it() {
        let (controller, chain) = open_chain(3).await;
        chain.borrow_mut().errors[1] = ErrorKind::Busy;

        let result = controller
            .request_to(1, Echo::new(Bytes::new()), TIMEOUT)
            .await;

        assert!(matches!(
            result,
            Err(Error::DeviceError {
                device: 1,
                kind: crate::ErrorKind::Busy,
                ..
            })
        ));
    }

    #[tokio::test]
    async fn a_payload_over_the_datagram_limit_is_rejected_and_the_limit_itself_passes() {
        let (controller, _) = open_chain(1).await;

        let at_limit = Bytes::from(vec![0x5A; MAX_PAYLOAD_SIZE]);
        let echoed = controller
            .request(Echo::new(at_limit.clone()), TIMEOUT)
            .await
            .unwrap();
        assert_eq!(echoed, vec![at_limit]);

        let result = controller
            .request(
                Echo::new(Bytes::from(vec![0; MAX_PAYLOAD_SIZE + 1])),
                TIMEOUT,
            )
            .await;
        assert!(matches!(
            result,
            Err(Error::InvalidPayload(PayloadError::PayloadTooLarge { len })) if len == MAX_PAYLOAD_SIZE + 1
        ));
    }

    #[tokio::test]
    async fn a_unit_index_past_the_chain_is_rejected() {
        let (controller, _) = open_chain(1).await;

        let result = controller
            .request_to(1, Echo::new(Bytes::new()), TIMEOUT)
            .await;

        assert!(matches!(result, Err(Error::InvalidDeviceIndex(1))));
    }

    #[tokio::test]
    async fn a_full_window_waits_until_the_unanswered_rounds_expire() {
        let (controller, chain) = open_chain(2).await;
        chain.borrow_mut().silent[1] = true;
        let opened_at = chain.borrow().now_ns;

        for _ in 0..=ARRAY_PIPELINE_WINDOW {
            controller.dispatch(ArrayHeartbeat).await.unwrap();
        }

        let sent = chain.borrow().sent.clone();
        assert_eq!(
            sent[ARRAY_PIPELINE_WINDOW].1 - opened_at,
            ROUND_TTL.as_nanos() as u64
        );
        let stats = controller.stats();
        assert_eq!(stats[0].sent, ARRAY_PIPELINE_WINDOW as u64 + 1);
        assert_eq!(stats[0].timeouts, 0);
        assert_eq!(stats[1].timeouts, ARRAY_PIPELINE_WINDOW as u64);
    }

    #[tokio::test]
    async fn a_dropped_request_without_a_timeout_frees_its_slot_after_the_round_ttl() {
        let (controller, chain) = open_chain(1).await;
        chain.borrow_mut().silent[0] = true;
        let opened_at = chain.borrow().now_ns;

        {
            let request = pin!(controller.request(ArrayHeartbeat, Duration::ZERO));
            let mut cx = core::task::Context::from_waker(core::task::Waker::noop());
            assert!(request.poll(&mut cx).is_pending());
        }
        for _ in 1..ARRAY_PIPELINE_WINDOW {
            controller.dispatch(ArrayHeartbeat).await.unwrap();
        }
        tokio::time::timeout(
            std::time::Duration::from_secs(5),
            controller.dispatch(ArrayHeartbeat),
        )
        .await
        .expect("the dropped round never left the window")
        .unwrap();

        let (_, at) = chain.borrow().sent[ARRAY_PIPELINE_WINDOW];
        assert_eq!(at - opened_at, ROUND_TTL.as_nanos() as u64);
        assert_eq!(controller.stats()[0].timeouts, ARRAY_PIPELINE_WINDOW as u64);
    }

    #[tokio::test]
    async fn answered_rounds_leave_the_window_at_once() {
        let (controller, chain) = open_chain(2).await;
        let opened_at = chain.borrow().now_ns;

        for _ in 0..=ARRAY_PIPELINE_WINDOW {
            controller.dispatch(ArrayHeartbeat).await.unwrap();
        }

        assert!(chain.borrow().sent.iter().all(|&(_, at)| at == opened_at));
    }

    #[tokio::test]
    async fn gateway_commands_do_not_take_a_window_slot() {
        let (controller, chain) = open_chain(1).await;
        chain.borrow_mut().silent[0] = true;
        let opened_at = chain.borrow().now_ns;

        for _ in 0..=ARRAY_PIPELINE_WINDOW {
            controller.dispatch(Echo::new(Bytes::new())).await.unwrap();
        }

        assert!(chain.borrow().sent.iter().all(|&(_, at)| at == opened_at));
        assert_eq!(controller.stats()[0].sent, 0);
    }

    #[tokio::test]
    async fn an_exclusive_round_waits_for_the_window_to_drain() {
        let (controller, chain) = open_chain(1).await;
        chain.borrow_mut().unanswered_frames = 1;
        let opened_at = chain.borrow().now_ns;

        controller.dispatch(ArrayHeartbeat).await.unwrap();
        controller.request(ArrayInit, TIMEOUT).await.unwrap();

        let (tag, at) = chain.borrow().sent[1];
        assert_eq!(
            (tag, at - opened_at),
            (Tag::ArrayInit, ROUND_TTL.as_nanos() as u64)
        );
    }

    #[tokio::test]
    async fn a_reply_is_awaited_without_a_deadline_until_the_future_is_dropped() {
        let (controller, chain) = open_chain(1).await;
        chain.borrow_mut().silent[0] = true;
        {
            let mut send = pin!(controller.send(crate::commands::ReleaseFailsafe));
            let polled = core::future::poll_fn(|cx| Poll::Ready(send.as_mut().poll(cx))).await;
            assert!(polled.is_pending());
            assert_eq!(controller.rounds.lock().next_expiry(), None);
        }
        let dropped_at = chain.borrow().now_ns;
        assert_eq!(
            controller.rounds.lock().next_expiry(),
            Some(dropped_at + ROUND_TTL.as_nanos() as u64)
        );
    }

    #[tokio::test]
    async fn a_per_device_frame_padded_with_nops_takes_a_window_slot() {
        let (controller, chain) = open_chain(2).await;
        chain.borrow_mut().unanswered_frames = 2 * ARRAY_PIPELINE_WINDOW;
        let opened_at = chain.borrow().now_ns;
        let frames = crate::Frames::encode(
            controller.geometry(),
            crate::commands::each(|dev: &crate::Device| {
                (dev.idx() == 1).then_some(crate::commands::ActivateModulationBank {
                    bank: tixel_rs_core::value::ModulationBank::B0,
                    transition_mode: tixel_rs_core::value::TransitionMode::Immediate,
                })
            }),
        )
        .unwrap();
        let frame = frames.frame(0).unwrap();
        assert_eq!(frame.datagrams()[0].tag, Tag::Echo);

        for _ in 0..=ARRAY_PIPELINE_WINDOW {
            controller.send_frame(frame).await.unwrap();
        }

        let sent = chain.borrow().sent.clone();
        assert_eq!(sent.len(), 2 * (ARRAY_PIPELINE_WINDOW + 1));
        assert_eq!(
            sent[2 * ARRAY_PIPELINE_WINDOW].1 - opened_at,
            ROUND_TTL.as_nanos() as u64
        );
    }

    #[tokio::test]
    async fn replies_are_counted_per_unit() {
        let (controller, chain) = open_chain(2).await;
        chain.borrow_mut().errors[1] = ErrorKind::UartTimeout;

        controller.dispatch(ArrayHeartbeat).await.unwrap();
        controller.dispatch(ArrayHeartbeat).await.unwrap();

        let stats = controller.stats();
        assert_eq!((stats[0].sent, stats[0].acked), (2, 2));
        assert_eq!(stats[0].device_errors, 0);
        assert_eq!((stats[1].acked, stats[1].device_errors), (0, 2));
    }

    #[tokio::test]
    async fn frames_in_flight_are_collected_in_the_order_they_were_sent() {
        let (controller, chain) = open_chain(2).await;
        chain.borrow_mut().errors[0] = ErrorKind::Busy;
        let frames = crate::Frames::encode(
            controller.geometry(),
            crate::commands::ConfigureFociGeometry,
        )
        .unwrap();
        let mut inflight = InflightFrames::default();
        for _ in 0..2 {
            inflight.push(
                controller
                    .send_frame(frames.frame(0).unwrap())
                    .await
                    .unwrap(),
            );
        }

        let first = inflight.collect_oldest(&controller).await.unwrap().unwrap();

        assert!(matches!(
            first.check(),
            Err(Error::DeviceError { device: 0, .. })
        ));
        assert!(first.results()[1].is_ok());
        assert_eq!(inflight.len(), 1);
        assert!(
            inflight
                .collect_oldest(&controller)
                .await
                .unwrap()
                .is_some()
        );
        assert!(
            inflight
                .collect_oldest(&controller)
                .await
                .unwrap()
                .is_none()
        );
    }

    #[tokio::test]
    async fn a_msg_id_still_waiting_for_a_reply_is_skipped_when_the_counter_wraps() {
        let (controller, chain) = open_chain(1).await;
        chain.borrow_mut().silent[0] = true;
        let stuck = controller.dispatch(ArrayHeartbeat).await.unwrap();
        chain.borrow_mut().silent[0] = false;

        for _ in 0..u16::MAX {
            controller.dispatch(Echo::new(Bytes::new())).await.unwrap();
        }
        let next = controller.dispatch(ArrayHeartbeat).await.unwrap();

        assert_eq!(next, stuck.wrapping_add(1));
    }

    #[tokio::test]
    async fn a_gateway_exclusive_round_waits_for_the_window_to_drain() {
        let (controller, chain) = open_chain(1).await;
        chain.borrow_mut().unanswered_frames = 1;
        let opened_at = chain.borrow().now_ns;

        controller.dispatch(ArrayHeartbeat).await.unwrap();
        controller
            .send(crate::commands::ReleaseFailsafe)
            .await
            .unwrap();

        let (tag, at) = chain.borrow().sent[1];
        assert_eq!(
            (tag, at - opened_at),
            (Tag::ReleaseFailsafe, ROUND_TTL.as_nanos() as u64)
        );
    }

    #[tokio::test]
    async fn a_frame_dropped_after_reaching_some_units_keeps_its_slot_until_the_round_ttl() {
        let (controller, chain) = open_chain(2).await;
        let frames = crate::Frames::encode(
            controller.geometry(),
            crate::commands::ConfigureFociGeometry,
        )
        .unwrap();
        let opened_at = chain.borrow().now_ns;
        chain.borrow_mut().sends_before_stall = Some(1);

        {
            let send = pin!(controller.send_frame(frames.frame(0).unwrap()));
            let mut cx = core::task::Context::from_waker(core::task::Waker::noop());
            assert!(send.poll(&mut cx).is_pending());
        }
        chain.borrow_mut().sends_before_stall = None;

        assert!(!controller.rounds.lock().has_room(true));
        assert_eq!(
            controller.rounds.lock().next_expiry(),
            Some(opened_at + ROUND_TTL.as_nanos() as u64)
        );
    }

    #[tokio::test]
    async fn a_frame_dropped_before_reaching_any_unit_frees_its_slot_at_once() {
        let (controller, chain) = open_chain(2).await;
        let frames = crate::Frames::encode(
            controller.geometry(),
            crate::commands::ConfigureFociGeometry,
        )
        .unwrap();
        chain.borrow_mut().sends_before_stall = Some(0);

        {
            let send = pin!(controller.send_frame(frames.frame(0).unwrap()));
            let mut cx = core::task::Context::from_waker(core::task::Waker::noop());
            assert!(send.poll(&mut cx).is_pending());
        }

        assert!(controller.rounds.lock().has_room(true));
    }

    #[tokio::test]
    async fn storing_the_phase_correction_resynchronizes_even_when_the_store_fails() {
        let (controller, chain) = open_chain(2).await;
        chain.borrow_mut().failing_tag = Some((
            Tag::ArrayStorePhaseCorrection,
            ErrorKind::PhaseCorrectionStoreFailed,
        ));

        let result = controller.store_phase_correction().await;

        assert!(matches!(
            result,
            Err(Error::DeviceError {
                kind: crate::ErrorKind::PhaseCorrectionStoreFailed,
                ..
            })
        ));
        let sent: Vec<Tag> = chain.borrow().sent.iter().map(|&(tag, _)| tag).collect();
        let stored = sent
            .iter()
            .position(|&t| t == Tag::ArrayStorePhaseCorrection)
            .unwrap();
        assert!(sent[stored..].contains(&Tag::ArrayRealign));
        assert!(!sent.contains(&Tag::ArrayInit));
    }

    #[tokio::test]
    async fn streaming_collects_the_frames_in_flight_before_a_synchronize() {
        let (controller, chain) = open_chain(1).await;
        chain.borrow_mut().free_run_polls = 60;
        let frames = crate::Frames::encode(
            controller.geometry(),
            (crate::commands::Clear, crate::commands::Synchronize),
        )
        .unwrap();

        controller.send_frames_streaming(&frames).await.unwrap();

        assert!(chain.borrow().now_ns > ROUND_TTL.as_nanos() as u64);
    }
}
