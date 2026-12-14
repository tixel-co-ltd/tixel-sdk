use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::net::Ipv6Addr;
use core::time::Duration;

use bytes::{Bytes, BytesMut};
use tixel_rs_core::protocol::{ALL_NODES, TixelHeader};
use zerocopy::FromBytes;

use crate::instruction::{
    AssignId, Discover, Instruction, ReadUnitInfo, ReadUnitInfoOutput, ResetId, Response, RxFrame,
    UnblockDownstream, UnblockDownstreamOutput,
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
        }
    }
}

impl core::error::Error for InitError {}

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
        }
    }
}

pub(crate) struct Initializer<'a, T> {
    transport: &'a T,
    pub(crate) config: InitializerConfig,
    pub(crate) msg_id: u16,
    discover_msg_ids: Vec<u16>,
    extra_discover_responses: usize,
}

impl<'a, T: Transport> Initializer<'a, T> {
    pub(crate) fn new(transport: &'a T, config: InitializerConfig) -> Self {
        Self {
            transport,
            config,
            msg_id: 0,
            discover_msg_ids: Vec::new(),
            extra_discover_responses: 0,
        }
    }

    pub(crate) async fn initialize(&mut self) -> Result<Vec<UnitEntry>, InitError> {
        let mut last_reason = String::new();
        for _ in 0..self.config.retry {
            match self.initialize_once().await {
                Ok(tbl) => return Ok(tbl),
                Err(InitError::Retry { reason }) => {
                    tracing::warn!("device discovery failed; retrying: {reason}");
                    last_reason = reason;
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
            let Some(unassigned) = self.discover().await? else {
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
            let unit_id = assigned.len() as u8;
            let addr = self.assign_id(unassigned, unit_id).await?;
            let output = self.unblock_downstream(addr, unit_id).await?;
            assigned.push(UnitEntry { unit_id, addr });
            if !output.downstream_link {
                return Ok(assigned);
            }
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

    async fn assign_id(
        &mut self,
        unassigned: Ipv6Addr,
        unit_id: u8,
    ) -> Result<Ipv6Addr, InitError> {
        loop {
            let current = self.msg_id;
            self.send_to(unassigned, &AssignId { unit_id }).await?;
            self.msg_id = self.msg_id.wrapping_add(1);
            if let Some(frame) = self
                .wait_for_response(current, self.config.unicast_timeout)
                .await?
            {
                return Ok(frame.src_addr);
            }
            if let Some(found) = self
                .read_unit_info()
                .await?
                .into_iter()
                .find(|entry| entry.unit_id == unit_id)
            {
                return Ok(found.addr);
            }
            tracing::warn!(
                device = unit_id,
                addr = %self.describe(unassigned),
                "no reply; retrying"
            );
        }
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
        if a_in_o && o_in_a && observed.len() == assigned.len() {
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

fn io_err(e: UdpError) -> InitError {
    InitError::Io {
        reason: e.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::convert::Infallible;
    use std::future::{Future, poll_fn, ready};
    use std::net::SocketAddrV6;
    use std::rc::Rc;
    use std::task::Poll;

    use tixel_protocol::{DownstreamFlagsResponse, Tag, TixelHeader, UnitInfoResponse};
    use tixel_rs_core::protocol::TIXEL_UDP_PORT;
    use zerocopy::{FromBytes, IntoBytes};

    use super::*;

    fn addr(unit_id: Option<u8>) -> Ipv6Addr {
        Ipv6Addr::new(
            0xfe80,
            0,
            0,
            0,
            0,
            0xff,
            0xfe00,
            unit_id.map_or(0x100, u16::from),
        )
    }

    fn entry(unit_id: u8) -> UnitEntry {
        UnitEntry {
            unit_id,
            addr: addr(Some(unit_id)),
        }
    }

    #[test]
    fn cross_check_detects_each_case() {
        type Init<'a> = Initializer<'a, SimTransport>;
        let a = vec![entry(0), entry(1)];

        assert_eq!(Init::cross_check(&a, &a), CrossCheckResult::Consistent);

        let mut extra = a.clone();
        extra.push(entry(7));
        assert_eq!(
            Init::cross_check(&a, &extra),
            CrossCheckResult::ExtraneousResponses
        );

        let mut twice = a.clone();
        twice.push(entry(0));
        assert_eq!(
            Init::cross_check(&a, &twice),
            CrossCheckResult::ExtraneousResponses,
            "two units holding the same id answer from the same address"
        );

        assert_eq!(
            Init::cross_check(&a, &a[..1]),
            CrossCheckResult::Insufficient
        );

        let wrong_addr = vec![
            entry(0),
            UnitEntry {
                unit_id: 1,
                addr: addr(Some(5)),
            },
        ];
        assert_eq!(
            Init::cross_check(&a, &wrong_addr),
            CrossCheckResult::Mismatch
        );
    }

    struct Sim {
        now_ns: u64,
        assigned: Vec<Option<u8>>,
        unblocked: Vec<bool>,
        duplicate_discover: bool,
        misses_reset_id: Option<usize>,
        lost_assign_ids: usize,
        lost_assign_id_replies: usize,
        assign_ids: usize,
        queue: VecDeque<(Ipv6Addr, Vec<u8>)>,
    }

    impl Sim {
        fn new(units: usize, duplicate_discover: bool) -> Self {
            Self {
                now_ns: 0,
                assigned: vec![None; units],
                unblocked: vec![false; units],
                duplicate_discover,
                misses_reset_id: None,
                lost_assign_ids: 0,
                lost_assign_id_replies: 0,
                assign_ids: 0,
                queue: VecDeque::new(),
            }
        }

        fn enumerated(units: usize) -> Self {
            let mut sim = Self::new(units, false);
            sim.assigned = (0..units).map(|i| Some(i as u8)).collect();
            sim.unblocked = vec![true; units];
            sim
        }

        fn addr(&self, index: usize) -> Ipv6Addr {
            addr(self.assigned[index])
        }

        fn reachable(&self, index: usize) -> bool {
            self.duplicate_discover || self.unblocked[..index].iter().all(|u| *u)
        }

        fn reply(&mut self, index: usize, msg_id: u16, tag: Tag, payload: &[u8]) {
            let frame = [TixelHeader::new(msg_id, tag).as_bytes(), payload].concat();
            let src = self.addr(index);
            self.queue.push_back((src, frame));
        }

        fn on_send(&mut self, dst: Ipv6Addr, tx: &[u8]) {
            let (header, body) = TixelHeader::read_from_prefix(tx).unwrap();
            let msg_id = header.msg_id();
            let units = self.assigned.len();
            let targets: Vec<usize> = (0..units)
                .filter(|&i| self.reachable(i) && (dst == ALL_NODES || self.addr(i) == dst))
                .collect();
            match header.tag() {
                Tag::ResetId => {
                    let missed = self.misses_reset_id.take();
                    for i in targets.into_iter().filter(|i| Some(*i) != missed) {
                        self.assigned[i] = None;
                        self.unblocked[i] = false;
                        self.reply(i, msg_id, Tag::ResetId, &[]);
                    }
                }
                Tag::Discover => {
                    let answering = if self.duplicate_discover { 2 } else { 1 };
                    let free: Vec<usize> = targets
                        .into_iter()
                        .filter(|i| self.assigned[*i].is_none())
                        .take(answering)
                        .collect();
                    for i in free {
                        self.reply(i, msg_id, Tag::Discover, &[]);
                    }
                }
                Tag::AssignId => {
                    self.assign_ids += 1;
                    if self.lost_assign_ids > 0 {
                        self.lost_assign_ids -= 1;
                        return;
                    }
                    let index = targets[0];
                    self.assigned[index] = Some(body[0]);
                    if self.lost_assign_id_replies > 0 {
                        self.lost_assign_id_replies -= 1;
                        return;
                    }
                    self.reply(index, msg_id, Tag::AssignId, &[]);
                }
                Tag::UnblockDownstream => {
                    for index in targets {
                        self.unblocked[index] = true;
                        let payload = DownstreamFlagsResponse::new(index + 1 < units);
                        self.reply(index, msg_id, Tag::UnblockDownstream, payload.as_bytes());
                    }
                }
                Tag::ReadUnitInfo => {
                    for index in targets {
                        let Some(unit_id) = self.assigned[index] else {
                            continue;
                        };
                        let payload = UnitInfoResponse::new(unit_id, true, false, false);
                        self.reply(index, msg_id, Tag::ReadUnitInfo, payload.as_bytes());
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
    async fn each_unit_is_addressed_where_its_assign_id_reply_came_from() {
        let transport = transport(&shared(Sim::new(3, false)));
        let mut init = initializer(&transport);
        let assigned = init.initialize_once().await.unwrap();
        assert_eq!(assigned, vec![entry(0), entry(1), entry(2)]);
        assert_eq!(init.extra_discover_responses, 0);
    }

    #[tokio::test]
    async fn a_lost_assign_id_is_resent_until_it_is_answered() {
        let mut sim = Sim::new(2, false);
        sim.lost_assign_ids = 10;
        let sim = shared(sim);
        let transport = transport(&sim);
        let mut init = initializer(&transport);
        let assigned = init.initialize_once().await.unwrap();
        assert_eq!(assigned, vec![entry(0), entry(1)]);
        assert_eq!(sim.borrow().assign_ids, 12);
    }

    #[tokio::test]
    async fn a_lost_assign_id_reply_is_found_at_the_new_address() {
        let mut sim = Sim::new(2, false);
        sim.lost_assign_id_replies = 1;
        let sim = shared(sim);
        let transport = transport(&sim);
        let mut init = initializer(&transport);
        let assigned = init.initialize_once().await.unwrap();
        assert_eq!(assigned, vec![entry(0), entry(1)]);
        assert_eq!(
            sim.borrow().assign_ids,
            2,
            "the unit already moved, so a resend to the unassigned address would never arrive"
        );
    }

    #[tokio::test]
    async fn a_unit_that_missed_reset_id_and_shares_an_id_forces_a_retry() {
        let mut sim = Sim::enumerated(3);
        sim.misses_reset_id = Some(0);
        let transport = transport(&shared(sim));
        let mut init = initializer(&transport);
        match init.initialize_once().await {
            Err(InitError::Retry { reason }) => {
                assert!(reason.contains("unexpected devices"), "{reason}");
            }
            other => panic!("expected Retry, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn a_missed_reset_id_recovers_on_the_next_cycle() {
        let mut sim = Sim::enumerated(3);
        sim.misses_reset_id = Some(0);
        let transport = transport(&shared(sim));
        let mut init = initializer(&transport);
        let assigned = init.initialize().await.unwrap();
        assert_eq!(assigned, vec![entry(0), entry(1), entry(2)]);
    }
}
