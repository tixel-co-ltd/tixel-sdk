use std::format;
use std::net::Ipv6Addr;
use std::string::{String, ToString};
use std::time::Duration;
use std::vec::Vec;

use bytes::{Bytes, BytesMut};
use tixel_rs_core::protocol::{ALL_NODES, TixelHeader};
use zerocopy::FromBytes;

use crate::instruction::{
    AssignId, Discover, Instruction, ReadUnitInfo, ReadUnitInfoOutput, ResetId, Response, RxFrame,
    UnblockDownstream, UnblockDownstreamOutput,
};
use crate::transport::{RECV_BUFFER_BYTES, Transport, TransportExt, build_frame};
use crate::udp::NetworkError;

#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UnitEntry {
    pub unit_id: u8,
    pub addr: Ipv6Addr,
}

#[derive(Debug, Clone, thiserror::Error)]
#[non_exhaustive]
pub enum DiscoveryError {
    #[error("power cycle required: {reason}")]
    RequirePowerCycle { reason: String },
    #[error("invalid response: {reason}")]
    InvalidResponse { reason: String },
    #[error("I/O error: {reason}")]
    Io { reason: String },
    #[error("retry: {reason}")]
    Retry { reason: String },
}

#[derive(Debug, PartialEq, Eq)]
enum CrossCheckResult {
    Consistent,
    ExtraneousResponses,
    Insufficient,
    Mismatch,
}

pub(crate) struct EnumeratorConfig {
    pub(crate) retry: usize,
    pub(crate) reset_settle: Duration,
    pub(crate) reset_collect: Duration,
    pub(crate) discover_timeout: Duration,
    pub(crate) unicast_timeout: Duration,
    pub(crate) read_unit_info_collect: Duration,
}

impl Default for EnumeratorConfig {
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

pub(crate) struct Enumerator<'a, T> {
    transport: &'a T,
    pub(crate) config: EnumeratorConfig,
    pub(crate) msg_id: u16,
    discover_msg_ids: Vec<u16>,
    extra_discover_responses: usize,
}

impl<'a, T: Transport> Enumerator<'a, T> {
    pub(crate) fn new(transport: &'a T, config: EnumeratorConfig) -> Self {
        Self {
            transport,
            config,
            msg_id: 0,
            discover_msg_ids: Vec::new(),
            extra_discover_responses: 0,
        }
    }

    pub(crate) async fn enumerate(&mut self) -> Result<Vec<UnitEntry>, DiscoveryError> {
        let mut last_reason = String::new();
        for _ in 0..self.config.retry {
            match self.enumerate_once().await {
                Ok(tbl) => return Ok(tbl),
                Err(DiscoveryError::Retry { reason }) => {
                    tracing::warn!("device discovery failed; retrying: {reason}");
                    last_reason = reason;
                }
                Err(e) => return Err(e),
            }
        }
        Err(DiscoveryError::RequirePowerCycle {
            reason: format!("discovery retry limit reached ({last_reason})"),
        })
    }

    async fn enumerate_once(&mut self) -> Result<Vec<UnitEntry>, DiscoveryError> {
        self.discover_msg_ids.clear();
        self.extra_discover_responses = 0;

        self.reset_id().await?;
        self.transport
            .sleep_until(self.transport.now() + self.config.reset_settle)
            .await;

        let assigned = self.assign_ids().await?;
        let observed = self.read_unit_info().await?;

        if self.extra_discover_responses > 0 {
            return Err(DiscoveryError::Retry {
                reason: format!(
                    "{} extra discovery responses: a device answered out of turn, \
                     so the device order may not follow the cabling",
                    self.extra_discover_responses
                ),
            });
        }

        match Self::cross_check(&assigned, &observed) {
            CrossCheckResult::Consistent => Ok(assigned),
            CrossCheckResult::ExtraneousResponses => Err(DiscoveryError::Retry {
                reason: "unexpected devices answered the discovery cross-check".to_string(),
            }),
            CrossCheckResult::Insufficient => Err(DiscoveryError::RequirePowerCycle {
                reason: "fewer devices answered than were discovered".to_string(),
            }),
            CrossCheckResult::Mismatch => Err(DiscoveryError::RequirePowerCycle {
                reason: "the devices disagree with the discovered order and addresses".to_string(),
            }),
        }
    }

    async fn reset_id(&mut self) -> Result<(), DiscoveryError> {
        self.send(self.transport.all_devices_dst(), &ResetId)
            .await?;
        let _ = self
            .collect_multicast_responses(self.config.reset_collect)
            .await?;
        self.msg_id = self.msg_id.wrapping_add(1);
        Ok(())
    }

    async fn assign_ids(&mut self) -> Result<Vec<UnitEntry>, DiscoveryError> {
        let mut assigned = Vec::<UnitEntry>::new();
        loop {
            let Some(unassigned) = self.discover().await? else {
                if assigned.is_empty() {
                    return Err(DiscoveryError::RequirePowerCycle {
                        reason: format!(
                            "no device responded to discovery (sent to {ALL_NODES}%{}). \
                             If a device is connected, check the host firewall: the reply comes \
                             from the device's own link-local address, which stateful firewalls \
                             drop as an unsolicited inbound flow",
                            self.transport.all_devices_dst().scope_id()
                        ),
                    });
                }
                return Err(DiscoveryError::Retry {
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

    async fn discover(&mut self) -> Result<Option<Ipv6Addr>, DiscoveryError> {
        self.send(self.transport.all_devices_dst(), &Discover)
            .await?;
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
                .map_err(|e| DiscoveryError::InvalidResponse {
                    reason: format!("{e}"),
                }),
            None => Ok(None),
        }
    }

    async fn assign_id(
        &mut self,
        unassigned: Ipv6Addr,
        unit_id: u8,
    ) -> Result<Ipv6Addr, DiscoveryError> {
        loop {
            let current = self.msg_id;
            self.send(
                self.transport.unicast_dst(unassigned),
                &AssignId { unit_id },
            )
            .await?;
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
                addr = %format!("{unassigned}%{}", self.transport.all_devices_dst().scope_id()),
                "no reply; retrying"
            );
        }
    }

    async fn unblock_downstream(
        &mut self,
        addr: Ipv6Addr,
        unit_id: u8,
    ) -> Result<UnblockDownstreamOutput, DiscoveryError> {
        let frame = loop {
            let current = self.msg_id;
            self.send(self.transport.unicast_dst(addr), &UnblockDownstream)
                .await?;
            self.msg_id = self.msg_id.wrapping_add(1);
            if let Some(frame) = self
                .wait_for_response(current, self.config.unicast_timeout)
                .await?
            {
                break frame;
            }
            tracing::debug!(tag = ?UnblockDownstream::tag(), "no reply");
            tracing::warn!(
                device = unit_id,
                addr = %format!("{addr}%{}", self.transport.all_devices_dst().scope_id()),
                "no reply; retrying"
            );
        };
        UnblockDownstream
            .create_response()
            .deserialize(frame)
            .map_err(|e| DiscoveryError::InvalidResponse {
                reason: format!("{e}"),
            })
    }

    async fn read_unit_info(&mut self) -> Result<Vec<UnitEntry>, DiscoveryError> {
        self.send(self.transport.all_devices_dst(), &ReadUnitInfo)
            .await?;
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
                        .map_err(|e| DiscoveryError::InvalidResponse {
                            reason: format!("{e}"),
                        })?;
                Ok(UnitEntry {
                    unit_id: out.unit_id,
                    addr: out.addr,
                })
            })
            .collect()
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

    async fn send<I: Instruction>(
        &mut self,
        dst: std::net::SocketAddrV6,
        instruction: &I,
    ) -> Result<(), DiscoveryError> {
        let frame = build_frame(self.msg_id, I::tag(), |buf: &mut BytesMut| {
            instruction.serialize(buf);
        });
        self.transport.send(dst, &frame).await.map_err(io_err)
    }

    async fn wait_for_response(
        &mut self,
        expected_msg_id: u16,
        timeout: Duration,
    ) -> Result<Option<RxFrame>, DiscoveryError> {
        let deadline = self.transport.now() + timeout;
        let mut buf = [0; RECV_BUFFER_BYTES];
        loop {
            let Some((len, src)) = self
                .transport
                .recv_until(&mut buf, deadline)
                .await
                .map_err(io_err)?
            else {
                return Ok(None);
            };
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
    }

    async fn collect_multicast_responses(
        &mut self,
        window: Duration,
    ) -> Result<Vec<RxFrame>, DiscoveryError> {
        let expected = self.msg_id;
        let deadline = self.transport.now() + window;
        let mut out = Vec::new();
        let mut buf = [0; RECV_BUFFER_BYTES];
        loop {
            let Some((len, src)) = self
                .transport
                .recv_until(&mut buf, deadline)
                .await
                .map_err(io_err)?
            else {
                return Ok(out);
            };
            let Some(frame) = parse_frame(src, &buf[..len]) else {
                continue;
            };
            if frame.header.msg_id() == expected {
                out.push(frame);
            } else if self.discover_msg_ids.contains(&frame.header.msg_id()) {
                self.extra_discover_responses += 1;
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

fn io_err(e: NetworkError) -> DiscoveryError {
    DiscoveryError::Io {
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
        type Subject<'a> = Enumerator<'a, SimTransport>;
        let a = vec![entry(0), entry(1)];

        assert_eq!(Subject::cross_check(&a, &a), CrossCheckResult::Consistent);

        let mut extra = a.clone();
        extra.push(entry(7));
        assert_eq!(
            Subject::cross_check(&a, &extra),
            CrossCheckResult::ExtraneousResponses
        );

        let mut twice = a.clone();
        twice.push(entry(0));
        assert_eq!(
            Subject::cross_check(&a, &twice),
            CrossCheckResult::ExtraneousResponses,
            "two units holding the same id answer from the same address"
        );

        assert_eq!(
            Subject::cross_check(&a, &a[..1]),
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
            Subject::cross_check(&a, &wrong_addr),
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
        type Error = Infallible;

        fn now(&self) -> Duration {
            Duration::from_nanos(self.0.borrow().now_ns)
        }

        fn sleep_until(&self, deadline: Duration) -> impl Future<Output = ()> {
            let mut sim = self.0.borrow_mut();
            sim.now_ns = sim.now_ns.max(u64::try_from(deadline.as_nanos()).unwrap());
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

        fn recv_from(
            &self,
            buf: &mut [u8],
        ) -> impl Future<Output = Result<(usize, SocketAddrV6), Infallible>> {
            poll_fn(move |_| match self.0.borrow_mut().queue.pop_front() {
                Some((src, frame)) => {
                    buf[..frame.len()].copy_from_slice(&frame);
                    Poll::Ready(Ok((
                        frame.len(),
                        SocketAddrV6::new(src, TIXEL_UDP_PORT, 0, 0),
                    )))
                }
                None => Poll::Pending,
            })
        }
    }

    fn shared(sim: Sim) -> Rc<RefCell<Sim>> {
        Rc::new(RefCell::new(sim))
    }

    fn transport(sim: &Rc<RefCell<Sim>>) -> SimTransport {
        SimTransport(sim.clone())
    }

    fn enumerator(transport: &SimTransport) -> Enumerator<'_, SimTransport> {
        Enumerator::new(
            transport,
            EnumeratorConfig {
                reset_settle: Duration::from_millis(1),
                reset_collect: Duration::from_millis(20),
                discover_timeout: Duration::from_millis(20),
                unicast_timeout: Duration::from_millis(20),
                read_unit_info_collect: Duration::from_millis(20),
                ..EnumeratorConfig::default()
            },
        )
    }

    #[tokio::test]
    async fn two_units_answering_one_discover_fail_enumeration() {
        let transport = transport(&shared(Sim::new(2, true)));
        let mut enumerator = enumerator(&transport);
        match enumerator.enumerate_once().await {
            Err(DiscoveryError::Retry { reason }) => {
                assert!(reason.contains("extra discovery responses"), "{reason}");
            }
            other => panic!("expected Retry, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn each_unit_is_addressed_where_its_assign_id_reply_came_from() {
        let transport = transport(&shared(Sim::new(3, false)));
        let mut enumerator = enumerator(&transport);
        let assigned = enumerator.enumerate_once().await.unwrap();
        assert_eq!(assigned, vec![entry(0), entry(1), entry(2)]);
        assert_eq!(enumerator.extra_discover_responses, 0);
    }

    #[tokio::test]
    async fn a_lost_assign_id_is_resent_until_it_is_answered() {
        let mut sim = Sim::new(2, false);
        sim.lost_assign_ids = 10;
        let sim = shared(sim);
        let transport = transport(&sim);
        let mut enumerator = enumerator(&transport);
        let assigned = enumerator.enumerate_once().await.unwrap();
        assert_eq!(assigned, vec![entry(0), entry(1)]);
        assert_eq!(sim.borrow().assign_ids, 12);
    }

    #[tokio::test]
    async fn a_lost_assign_id_reply_is_found_at_the_new_address() {
        let mut sim = Sim::new(2, false);
        sim.lost_assign_id_replies = 1;
        let sim = shared(sim);
        let transport = transport(&sim);
        let mut enumerator = enumerator(&transport);
        let assigned = enumerator.enumerate_once().await.unwrap();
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
        let mut enumerator = enumerator(&transport);
        match enumerator.enumerate_once().await {
            Err(DiscoveryError::Retry { reason }) => {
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
        let mut enumerator = enumerator(&transport);
        let assigned = enumerator.enumerate().await.unwrap();
        assert_eq!(assigned, vec![entry(0), entry(1), entry(2)]);
    }
}
