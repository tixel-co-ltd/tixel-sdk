use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::net::Ipv6Addr;
use core::time::Duration;

use bytes::{Bytes, BytesMut};
use tixel_rs_core::protocol::{ALL_NODES, TixelHeader};
use zerocopy::FromBytes;

use crate::instruction::{
    AssignId, BumpMacSalt, Discover, Instruction, ReadUnitInfo, ReadUnitInfoOutput, ResetId,
    Response, RxFrame, UnblockDownstream, UnblockDownstreamOutput,
};
use crate::transport::Transport;
use crate::udp::{Channel, RECV_BUFFER_BYTES, UdpError, build_frame};

#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UnitEntry {
    pub unit_id: u8,
    pub addr: Ipv6Addr,
}

#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum InitError {
    RequirePowerCycle { reason: String },
    InvalidResponse { reason: String },
    Io { reason: String },
    Retry { reason: String },
    DuplicateAddress { addr: Ipv6Addr, device: usize },
}

impl core::fmt::Display for InitError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::RequirePowerCycle { reason } => {
                write!(f, "power cycle required: {reason}")
            }
            Self::InvalidResponse { reason } => write!(f, "invalid response: {reason}"),
            Self::Io { reason } => write!(f, "I/O error: {reason}"),
            Self::Retry { reason } => write!(f, "retry: {reason}"),
            Self::DuplicateAddress { addr, device } => write!(
                f,
                "two devices answer at {addr}: device {device} shares its MAC address with another device"
            ),
        }
    }
}

impl core::error::Error for InitError {}

const MAC_SALT_EXTRA_CYCLES: usize = 2;

#[derive(Debug, PartialEq, Eq)]
enum CrossCheckResult {
    Consistent,
    ExtraneousResponses,
    Insufficient,
    Mismatch,
}

pub(crate) struct InitializerConfig {
    pub(crate) retry: usize,
    pub(crate) reset_settle: Duration,
    pub(crate) reset_collect: Duration,
    pub(crate) discover_timeout: Duration,
    pub(crate) unicast_timeout: Duration,
    pub(crate) read_unit_info_collect: Duration,
    pub(crate) auto_bump_mac_salt: bool,
    pub(crate) mac_salt_reboot_wait: Duration,
}

impl Default for InitializerConfig {
    fn default() -> Self {
        Self {
            retry: 3,
            reset_settle: Duration::from_millis(200),
            reset_collect: Duration::from_millis(500),
            discover_timeout: Duration::from_millis(200),
            unicast_timeout: Duration::from_millis(200),
            read_unit_info_collect: Duration::from_millis(200),
            auto_bump_mac_salt: true,
            mac_salt_reboot_wait: Duration::from_secs(12),
        }
    }
}

pub(crate) struct Initializer<'a, T> {
    transport: &'a T,
    pub(crate) config: InitializerConfig,
    pub(crate) msg_id: u16,
    discover_msg_ids: Vec<u16>,
    extra_discover_responses: usize,
    mac_salt_bumps: usize,
    min_units: usize,
}

impl<'a, T: Transport> Initializer<'a, T> {
    pub(crate) fn new(transport: &'a T, config: InitializerConfig) -> Self {
        Self {
            transport,
            config,
            msg_id: 0,
            discover_msg_ids: Vec::new(),
            extra_discover_responses: 0,
            mac_salt_bumps: 0,
            min_units: 0,
        }
    }

    pub(crate) async fn initialize(&mut self) -> Result<Vec<UnitEntry>, InitError> {
        let mut last_reason = String::new();
        let mut budget = self.config.retry;
        self.mac_salt_bumps = 0;
        self.min_units = 0;
        while budget > 0 {
            budget -= 1;
            let bumps_before = self.mac_salt_bumps;
            match self.initialize_once().await {
                Ok(tbl) => return Ok(tbl),
                Err(InitError::Retry { reason }) => {
                    tracing::warn!("device discovery failed; retrying: {reason}");
                    last_reason = reason;
                    if self.mac_salt_bumps > bumps_before {
                        budget += MAC_SALT_EXTRA_CYCLES;
                    }
                }
                Err(e) => return Err(e),
            }
        }
        Err(InitError::RequirePowerCycle {
            reason: format!("initialization retry limit reached ({last_reason})"),
        })
    }

    async fn initialize_once(&mut self) -> Result<Vec<UnitEntry>, InitError> {
        self.discover_msg_ids.clear();
        self.extra_discover_responses = 0;

        self.reset_id().await?;
        self.sleep(self.config.reset_settle).await;

        let assigned = self.enumerate().await?;
        if assigned.len() < self.min_units {
            return Err(InitError::Retry {
                reason: format!(
                    "device discovery found {} devices but a previous cycle already saw {}; \
                     the device that just restarted is probably still bringing its link to the next device up",
                    assigned.len(),
                    self.min_units
                ),
            });
        }
        let observed = self.read_unit_info().await?;

        if self.extra_discover_responses > 0 {
            return Err(InitError::Retry {
                reason: format!(
                    "{} extra discovery responses: a device answered out of turn, \
                     so the device order may not follow the cabling",
                    self.extra_discover_responses
                ),
            });
        }

        match Self::cross_check(&assigned, &observed) {
            CrossCheckResult::Consistent => Ok(assigned),
            CrossCheckResult::ExtraneousResponses => Err(InitError::Retry {
                reason: "unexpected devices answered the discovery cross-check".to_string(),
            }),
            CrossCheckResult::Insufficient => Err(InitError::RequirePowerCycle {
                reason: "fewer devices answered than were discovered".to_string(),
            }),
            CrossCheckResult::Mismatch => Err(InitError::RequirePowerCycle {
                reason: "the devices disagree with the discovered order and addresses".to_string(),
            }),
        }
    }

    async fn sleep(&self, duration: Duration) {
        self.transport.sleep(duration).await;
    }

    async fn reset_id(&mut self) -> Result<(), InitError> {
        self.send_multicast(ResetId).await?;
        let _ = self
            .collect_multicast_responses(self.config.reset_collect)
            .await?;
        self.msg_id = self.msg_id.wrapping_add(1);
        Ok(())
    }

    async fn enumerate(&mut self) -> Result<Vec<UnitEntry>, InitError> {
        let mut assigned = Vec::<UnitEntry>::new();
        loop {
            let Some(addr) = self.discover().await? else {
                if assigned.is_empty() {
                    return Err(InitError::RequirePowerCycle {
                        reason: format!(
                            "no device responded to discovery (sent to {ALL_NODES}%{}). \
                             If a device is connected, check the host firewall: the reply comes \
                             from the device's own link-local address, which stateful firewalls \
                             drop as an unsolicited inbound flow",
                            self.scope_id()
                        ),
                    });
                }
                return Err(InitError::Retry {
                    reason: "device discovery stopped early (is the chain broken?)".to_string(),
                });
            };
            if let Some(dup) = assigned.iter().find(|entry| entry.addr == addr).copied() {
                let seen = assigned.len() + 1;
                return Err(self.recover_mac_collision(dup, seen).await);
            }
            let unit_id = assigned.len() as u8;
            self.assign_id(addr, unit_id).await?;
            let output = self.unblock_downstream(addr, unit_id).await?;
            assigned.push(UnitEntry { unit_id, addr });
            if !output.downstream_link {
                if let Some(dup) = first_duplicate(&assigned) {
                    let seen = assigned.len();
                    return Err(self.recover_mac_collision(dup, seen).await);
                }
                return Ok(assigned);
            }
        }
    }

    async fn recover_mac_collision(&mut self, dup: UnitEntry, seen: usize) -> InitError {
        if !self.config.auto_bump_mac_salt || self.mac_salt_bumps >= self.config.retry {
            return InitError::DuplicateAddress {
                addr: dup.addr,
                device: usize::from(dup.unit_id),
            };
        }

        let current = self.msg_id;
        let instruction = BumpMacSalt {
            unit_id: dup.unit_id,
        };
        if let Err(e) = self.send_multicast(instruction).await {
            return e;
        }
        self.msg_id = self.msg_id.wrapping_add(1);
        let acked = match self
            .wait_for_response(current, self.config.unicast_timeout)
            .await
        {
            Ok(frame) => frame.is_some(),
            Err(e) => return e,
        };
        if !acked {
            return InitError::DuplicateAddress {
                addr: dup.addr,
                device: usize::from(dup.unit_id),
            };
        }
        self.mac_salt_bumps += 1;
        self.min_units = self.min_units.max(seen);
        self.sleep(self.config.mac_salt_reboot_wait).await;
        InitError::Retry {
            reason: format!(
                "two devices answer at {}; moved device {} to a new address",
                self.describe(dup.addr),
                dup.unit_id
            ),
        }
    }

    async fn discover(&mut self) -> Result<Option<Ipv6Addr>, InitError> {
        self.send_multicast(Discover).await?;
        let current_msg_id = self.msg_id;
        self.discover_msg_ids.push(current_msg_id);
        self.msg_id = self.msg_id.wrapping_add(1);
        match self
            .wait_for_response(current_msg_id, self.config.discover_timeout)
            .await?
        {
            Some(frame) => Discover
                .create_response()
                .deserialize(frame)
                .map(Some)
                .map_err(|e| InitError::InvalidResponse {
                    reason: format!("{e}"),
                }),
            None => Ok(None),
        }
    }

    async fn exchange_until_answered<I: Instruction>(
        &mut self,
        addr: Ipv6Addr,
        unit_id: u8,
        instruction: I,
    ) -> Result<RxFrame, InitError> {
        loop {
            let current = self.msg_id;
            self.send_to(addr, &instruction).await?;
            self.msg_id = self.msg_id.wrapping_add(1);
            if let Some(frame) = self
                .wait_for_response(current, self.config.unicast_timeout)
                .await?
                && frame.src_addr == addr
            {
                return Ok(frame);
            }
            tracing::debug!(tag = ?I::tag(), "no reply");
            tracing::warn!(
                device = unit_id,
                addr = %self.describe(addr),
                "no reply; retrying"
            );
        }
    }

    async fn assign_id(&mut self, addr: Ipv6Addr, unit_id: u8) -> Result<(), InitError> {
        self.exchange_until_answered(addr, unit_id, AssignId { unit_id })
            .await
            .map(|_| ())
    }

    async fn unblock_downstream(
        &mut self,
        addr: Ipv6Addr,
        unit_id: u8,
    ) -> Result<UnblockDownstreamOutput, InitError> {
        let frame = self
            .exchange_until_answered(addr, unit_id, UnblockDownstream)
            .await?;
        UnblockDownstream
            .create_response()
            .deserialize(frame)
            .map_err(|e| InitError::InvalidResponse {
                reason: format!("{e}"),
            })
    }

    async fn read_unit_info(&mut self) -> Result<Vec<UnitEntry>, InitError> {
        self.send_multicast(ReadUnitInfo).await?;
        let frames = self
            .collect_multicast_responses(self.config.read_unit_info_collect)
            .await?;
        self.msg_id = self.msg_id.wrapping_add(1);

        let mut response = ReadUnitInfo.create_response();
        frames
            .into_iter()
            .map(|frame| {
                let out: ReadUnitInfoOutput =
                    response
                        .deserialize(frame)
                        .map_err(|e| InitError::InvalidResponse {
                            reason: format!("{e}"),
                        })?;
                Ok(UnitEntry {
                    unit_id: out.unit_id,
                    addr: out.addr,
                })
            })
            .collect()
    }

    fn scope_id(&self) -> u32 {
        self.transport.all_devices_dst().scope_id()
    }

    fn describe(&self, addr: Ipv6Addr) -> String {
        format!("{addr}%{}", self.scope_id())
    }

    fn cross_check(assigned: &[UnitEntry], observed: &[UnitEntry]) -> CrossCheckResult {
        let subset = |a: &[UnitEntry], b: &[UnitEntry]| a.iter().all(|entry| b.contains(entry));
        let a_in_o = subset(assigned, observed);
        let o_in_a = subset(observed, assigned);
        if a_in_o && o_in_a {
            return CrossCheckResult::Consistent;
        }
        if a_in_o {
            return CrossCheckResult::ExtraneousResponses;
        }
        if o_in_a {
            return CrossCheckResult::Insufficient;
        }
        CrossCheckResult::Mismatch
    }

    async fn send_multicast<I: Instruction>(&mut self, instruction: I) -> Result<(), InitError> {
        self.send(self.transport.all_devices_dst(), &instruction)
            .await
    }

    async fn send_to<I: Instruction>(
        &mut self,
        addr: Ipv6Addr,
        instruction: &I,
    ) -> Result<(), InitError> {
        self.send(self.transport.unicast_dst(addr), instruction)
            .await
    }

    async fn send<I: Instruction>(
        &mut self,
        dst: core::net::SocketAddrV6,
        instruction: &I,
    ) -> Result<(), InitError> {
        let frame = build_frame(self.msg_id, I::tag(), |buf: &mut BytesMut| {
            instruction.serialize(buf);
        });
        self.transport.send(dst, &frame).await.map_err(io_err)
    }

    async fn wait_for_response(
        &mut self,
        expected_msg_id: u16,
        timeout: Duration,
    ) -> Result<Option<RxFrame>, InitError> {
        let deadline = T::after(self.transport.now(), timeout);
        let mut buf = [0; RECV_BUFFER_BYTES];
        loop {
            while let Some((len, src)) = self.transport.try_recv(&mut buf).map_err(io_err)? {
                let Some(frame) = parse_frame(src, &buf[..len]) else {
                    continue;
                };
                if frame.header.msg_id() == expected_msg_id {
                    return Ok(Some(frame));
                }
                if self.discover_msg_ids.contains(&frame.header.msg_id()) {
                    self.extra_discover_responses += 1;
                }
            }
            if !self
                .transport
                .readable_until(Some(deadline))
                .await
                .map_err(io_err)?
            {
                return Ok(None);
            }
        }
    }

    async fn collect_multicast_responses(
        &mut self,
        window: Duration,
    ) -> Result<Vec<RxFrame>, InitError> {
        let expected = self.msg_id;
        let deadline = T::after(self.transport.now(), window);
        let mut out = Vec::new();
        let mut buf = [0; RECV_BUFFER_BYTES];
        loop {
            while let Some((len, src)) = self.transport.try_recv(&mut buf).map_err(io_err)? {
                let Some(frame) = parse_frame(src, &buf[..len]) else {
                    continue;
                };
                if frame.header.msg_id() == expected {
                    out.push(frame);
                } else if self.discover_msg_ids.contains(&frame.header.msg_id()) {
                    self.extra_discover_responses += 1;
                }
            }
            if !self
                .transport
                .readable_until(Some(deadline))
                .await
                .map_err(io_err)?
            {
                return Ok(out);
            }
        }
    }
}

fn parse_frame(src_addr: Ipv6Addr, bytes: &[u8]) -> Option<RxFrame> {
    let (header, payload) = TixelHeader::read_from_prefix(bytes).ok()?;
    Some(RxFrame {
        src_addr,
        header,
        payload: Bytes::copy_from_slice(payload),
    })
}

fn first_duplicate(assigned: &[UnitEntry]) -> Option<UnitEntry> {
    assigned.iter().enumerate().find_map(|(i, entry)| {
        assigned[..i]
            .iter()
            .find(|first| first.addr == entry.addr)
            .copied()
    })
}

fn io_err(e: UdpError) -> InitError {
    InitError::Io {
        reason: e.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::{HashSet, VecDeque};
    use std::convert::Infallible;
    use std::future::{Future, poll_fn, ready};
    use std::net::SocketAddrV6;
    use std::rc::Rc;
    use std::task::Poll;

    use tixel_protocol::{DownstreamFlagsResponse, Tag, TixelHeader, UnitInfoResponse};
    use tixel_rs_core::protocol::TIXEL_UDP_PORT;
    use zerocopy::{FromBytes, IntoBytes};

    use super::*;

    fn entry(unit_id: u8, last: u16) -> UnitEntry {
        UnitEntry {
            unit_id,
            addr: Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0xff, 0xfe00, last),
        }
    }

    #[test]
    fn cross_check_detects_each_case() {
        type Init<'a> = Initializer<'a, SimTransport>;
        let a = vec![entry(0, 3), entry(1, 4)];

        assert_eq!(Init::cross_check(&a, &a), CrossCheckResult::Consistent);

        let mut extra = a.clone();
        extra.push(entry(7, 9));
        assert_eq!(
            Init::cross_check(&a, &extra),
            CrossCheckResult::ExtraneousResponses
        );

        assert_eq!(
            Init::cross_check(&a, &a[..1]),
            CrossCheckResult::Insufficient
        );

        let wrong_addr = vec![entry(0, 3), entry(1, 5)];
        assert_eq!(
            Init::cross_check(&a, &wrong_addr),
            CrossCheckResult::Mismatch
        );
    }

    struct Sim {
        now_ns: u64,
        units: Vec<Ipv6Addr>,
        assigned: Vec<Option<u8>>,
        duplicate_discover: bool,
        bumps: Vec<u8>,
        next_addr: u16,
        bump_is_ineffective: bool,
        blocked_below: Option<usize>,
        link_down_at: Option<usize>,
        flap_link_after_bump: bool,
        unanswered_assign_ids: usize,
        assign_ids: usize,
        queue: VecDeque<(Ipv6Addr, Vec<u8>)>,
    }

    impl Sim {
        fn new(units: usize, duplicate_discover: bool) -> Self {
            Self {
                now_ns: 0,
                units: (0..units).map(|i| entry(0, 3 + i as u16).addr).collect(),
                assigned: vec![None; units],
                duplicate_discover,
                bumps: Vec::new(),
                next_addr: 3 + units as u16,
                bump_is_ineffective: false,
                blocked_below: None,
                link_down_at: None,
                flap_link_after_bump: false,
                unanswered_assign_ids: 0,
                assign_ids: 0,
                queue: VecDeque::new(),
            }
        }

        fn colliding(units: usize, at: usize, partner: usize) -> Self {
            let mut sim = Self::new(units, false);
            sim.units[at] = sim.units[partner];
            sim
        }

        fn reply(&mut self, index: usize, msg_id: u16, tag: Tag, payload: &[u8]) {
            let frame = [TixelHeader::new(msg_id, tag).as_bytes(), payload].concat();
            self.queue.push_back((self.units[index], frame));
        }

        fn on_send(&mut self, dst: Ipv6Addr, tx: &[u8]) {
            let (header, body) = TixelHeader::read_from_prefix(tx).unwrap();
            let msg_id = header.msg_id();
            match header.tag() {
                Tag::ResetId => {
                    let reach = self.blocked_below.unwrap_or(self.units.len());
                    self.assigned
                        .iter_mut()
                        .take(reach + 1)
                        .for_each(|a| *a = None);
                    for i in 0..self.units.len() {
                        self.reply(i, msg_id, Tag::ResetId, &[]);
                    }
                }
                Tag::Discover => {
                    let free: Vec<usize> = (0..self.units.len())
                        .filter(|i| self.assigned[*i].is_none())
                        .collect();
                    let answering = if self.duplicate_discover { 2 } else { 1 };
                    for i in free.into_iter().take(answering) {
                        self.reply(i, msg_id, Tag::Discover, &[]);
                    }
                }
                Tag::AssignId => {
                    let index = self.units.iter().position(|a| *a == dst).unwrap();
                    self.assigned[index] = Some(body[0]);
                    self.assign_ids += 1;
                    if self.unanswered_assign_ids > 0 {
                        self.unanswered_assign_ids -= 1;
                        return;
                    }
                    self.reply(index, msg_id, Tag::AssignId, &[]);
                }
                Tag::UnblockDownstream => {
                    let index = self.units.iter().position(|a| *a == dst).unwrap();
                    if self.blocked_below == Some(index) {
                        self.blocked_below = None;
                    }
                    let mut link = index + 1 < self.units.len();
                    if self.link_down_at == Some(index) {
                        self.link_down_at = None;
                        link = false;
                    }
                    let payload = DownstreamFlagsResponse::new(link);
                    self.reply(index, msg_id, Tag::UnblockDownstream, payload.as_bytes());
                }
                Tag::ReadUnitInfo => {
                    for index in 0..self.units.len() {
                        let Some(unit_id) = self.assigned[index] else {
                            continue;
                        };
                        let payload = UnitInfoResponse::new(unit_id, true, false, false, 0);
                        self.reply(index, msg_id, Tag::ReadUnitInfo, payload.as_bytes());
                    }
                }
                Tag::GatewayBumpMacSalt => {
                    let unit_id = body[0];
                    let Some(index) = self.assigned.iter().position(|a| *a == Some(unit_id)) else {
                        return;
                    };
                    self.bumps.push(unit_id);
                    self.reply(index, msg_id, Tag::GatewayBumpMacSalt, &[]);
                    if !self.bump_is_ineffective {
                        self.units[index] = entry(0, self.next_addr).addr;
                        self.next_addr += 1;
                    }
                    self.assigned[index] = None;
                    self.blocked_below = Some(index);
                    if self.flap_link_after_bump {
                        self.link_down_at = Some(index);
                    }
                }
                other => panic!("unexpected tag {other:?}"),
            }
        }
    }

    #[derive(Clone)]
    struct SimTransport(Rc<RefCell<Sim>>);

    impl Transport for SimTransport {
        type Instant = u64;
        type Error = Infallible;

        fn now(&self) -> u64 {
            self.0.borrow().now_ns
        }

        fn signed_nanos_between(earlier: u64, later: u64) -> i128 {
            i128::from(later) - i128::from(earlier)
        }

        fn after(instant: u64, duration: Duration) -> u64 {
            instant + u64::try_from(duration.as_nanos()).unwrap()
        }

        fn sleep_until(&self, deadline: u64) -> impl Future<Output = ()> {
            let mut sim = self.0.borrow_mut();
            sim.now_ns = sim.now_ns.max(deadline);
            ready(())
        }

        fn all_devices_dst(&self) -> SocketAddrV6 {
            SocketAddrV6::new(ALL_NODES, TIXEL_UDP_PORT, 0, 0)
        }

        fn send_to(
            &self,
            dst: SocketAddrV6,
            datagram: &[u8],
        ) -> impl Future<Output = Result<(), Infallible>> {
            self.0.borrow_mut().on_send(*dst.ip(), datagram);
            ready(Ok(()))
        }

        fn try_recv_from(
            &self,
            buf: &mut [u8],
        ) -> Result<Option<(usize, SocketAddrV6, u64)>, Infallible> {
            let mut sim = self.0.borrow_mut();
            let now = sim.now_ns;
            Ok(sim.queue.pop_front().map(|(src, frame)| {
                buf[..frame.len()].copy_from_slice(&frame);
                (
                    frame.len(),
                    SocketAddrV6::new(src, TIXEL_UDP_PORT, 0, 0),
                    now,
                )
            }))
        }

        async fn readable(&self) -> Result<(), Infallible> {
            poll_fn(|_| {
                if self.0.borrow().queue.is_empty() {
                    Poll::Pending
                } else {
                    Poll::Ready(Ok(()))
                }
            })
            .await
        }
    }

    fn shared(sim: Sim) -> Rc<RefCell<Sim>> {
        Rc::new(RefCell::new(sim))
    }

    fn transport(sim: &Rc<RefCell<Sim>>) -> SimTransport {
        SimTransport(sim.clone())
    }

    fn initializer(transport: &SimTransport) -> Initializer<'_, SimTransport> {
        Initializer::new(
            transport,
            InitializerConfig {
                reset_settle: Duration::from_millis(1),
                reset_collect: Duration::from_millis(20),
                discover_timeout: Duration::from_millis(20),
                unicast_timeout: Duration::from_millis(20),
                read_unit_info_collect: Duration::from_millis(20),
                mac_salt_reboot_wait: Duration::from_millis(1),
                ..InitializerConfig::default()
            },
        )
    }

    #[tokio::test]
    async fn two_units_answering_one_discover_fail_enumeration() {
        let transport = transport(&shared(Sim::new(2, true)));
        let mut init = initializer(&transport);
        match init.initialize_once().await {
            Err(InitError::Retry { reason }) => {
                assert!(reason.contains("extra discovery responses"), "{reason}");
            }
            other => panic!("expected Retry, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn a_healthy_chain_does_not_report_extra_discover_responses() {
        let transport = transport(&shared(Sim::new(2, false)));
        let mut init = initializer(&transport);
        let assigned = init.initialize_once().await.unwrap();
        assert_eq!(assigned.len(), 2);
        assert_eq!(init.extra_discover_responses, 0);
    }

    #[tokio::test]
    async fn an_unanswered_assign_id_is_retried_until_it_is_answered() {
        let mut sim = Sim::new(2, false);
        sim.unanswered_assign_ids = 10;
        let sim = shared(sim);
        let transport = transport(&sim);
        let mut init = initializer(&transport);
        let assigned = init.initialize_once().await.unwrap();
        assert_eq!(assigned.len(), 2);
        assert_eq!(sim.borrow().assign_ids, 12);
    }

    #[tokio::test]
    async fn a_shared_address_without_auto_recovery_is_reported() {
        let sim = shared(Sim::colliding(3, 2, 1));
        let transport = transport(&sim);
        let mut init = initializer(&transport);
        init.config.auto_bump_mac_salt = false;
        match init.initialize_once().await {
            Err(InitError::DuplicateAddress { device, .. }) => assert_eq!(device, 1),
            other => panic!("expected DuplicateAddress, got {other:?}"),
        }
        assert!(sim.borrow().bumps.is_empty());
    }

    #[tokio::test]
    async fn a_shared_address_moves_the_assigned_unit_and_retries() {
        let sim = shared(Sim::colliding(3, 2, 1));
        let transport = transport(&sim);
        let mut init = initializer(&transport);
        match init.initialize_once().await {
            Err(InitError::Retry { reason }) => assert!(reason.contains("new address"), "{reason}"),
            other => panic!("expected Retry, got {other:?}"),
        }
        assert_eq!(sim.borrow().bumps, vec![1]);
    }

    #[tokio::test]
    async fn a_shared_address_recovers_within_the_retry_budget() {
        let sim = shared(Sim::colliding(6, 5, 1));
        let transport = transport(&sim);
        let mut init = initializer(&transport);
        let assigned = init.initialize().await.unwrap();
        assert_eq!(assigned.len(), 6);
        let addrs: HashSet<_> = assigned.iter().map(|entry| entry.addr).collect();
        assert_eq!(addrs.len(), 6, "every unit ends on its own address");
        assert_eq!(sim.borrow().bumps, vec![1]);
    }

    #[tokio::test]
    async fn a_bump_buys_the_extra_cycles_its_reboot_costs() {
        let sim = shared(Sim::colliding(6, 5, 1));
        let transport = transport(&sim);
        let mut init = initializer(&transport);
        init.config.retry = 1;
        let assigned = init.initialize().await.unwrap();
        assert_eq!(assigned.len(), 6, "one retry alone cannot cover a reboot");
        assert_eq!(sim.borrow().bumps, vec![1]);
    }

    #[tokio::test]
    async fn a_short_enumeration_after_a_bump_retries_instead_of_reporting_success() {
        let mut sim = Sim::colliding(3, 2, 1);
        sim.flap_link_after_bump = true;
        let sim = shared(sim);
        let transport = transport(&sim);
        let mut init = initializer(&transport);
        let assigned = init.initialize().await.unwrap();
        assert_eq!(
            assigned.len(),
            3,
            "a cycle that stops at the unit still bringing its link up must not be accepted"
        );
        assert_eq!(sim.borrow().bumps, vec![1]);
    }

    #[tokio::test]
    async fn a_bump_that_never_takes_effect_stops_instead_of_looping() {
        let mut sim = Sim::colliding(3, 2, 1);
        sim.bump_is_ineffective = true;
        let sim = shared(sim);
        let transport = transport(&sim);
        let mut init = initializer(&transport);
        match init.initialize().await {
            Err(InitError::DuplicateAddress { device, .. }) => assert_eq!(device, 1),
            other => panic!("expected DuplicateAddress, got {other:?}"),
        }
        assert_eq!(sim.borrow().bumps.len(), init.config.retry);
    }
}
