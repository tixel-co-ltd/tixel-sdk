use std::cell::RefCell;
use std::collections::VecDeque;
use std::convert::Infallible;
use std::future::{Future, poll_fn, ready};
use std::net::{Ipv6Addr, SocketAddrV6};
use std::num::NonZeroU16;
use std::rc::Rc;
use std::task::Poll;
use std::time::Duration;

use tixel_protocol::{
    DownstreamFlagsResponse, SyncState, SyncStatus, SynchronizeResponse, UnitInfoResponse,
};
use tixel_rs_core::geometry::{Geometry, Tixel};
use tixel_rs_core::protocol::{ALL_NODES, ErrorKind, TIXEL_UDP_PORT, Tag, TixelHeader};
use tixel_rs_core::value::{ControlPoints, SamplingConfig};
use zerocopy::{FromBytes, IntoBytes};

use crate::commands::{FociStm, FociStmOption};
use crate::controller::Controller;
use crate::datagram::Frames;
use crate::transport::Transport;
use crate::udp::TransportOption;

pub(crate) async fn open_chain(units: usize) -> (Controller<ChainTransport>, Rc<RefCell<Chain>>) {
    open_chain_with(
        units,
        &TransportOption {
            init_on_open: false,
            ..TransportOption::default()
        },
    )
    .await
}

pub(crate) async fn open_chain_with(
    units: usize,
    option: &TransportOption,
) -> (Controller<ChainTransport>, Rc<RefCell<Chain>>) {
    open_chain_configured(units, option, |_| {}).await
}

pub(crate) async fn open_chain_configured(
    units: usize,
    option: &TransportOption,
    configure: impl FnOnce(&mut Chain),
) -> (Controller<ChainTransport>, Rc<RefCell<Chain>>) {
    let mut chain = Chain::new(units);
    configure(&mut chain);
    let chain = Rc::new(RefCell::new(chain));
    let geometry = Geometry::new(vec![Tixel::default(); units]);
    let controller = Controller::open_with(&geometry, ChainTransport(chain.clone()), option)
        .await
        .unwrap();
    (controller, chain)
}

pub(crate) struct Chain {
    pub(crate) now_ns: u64,
    assigned: Vec<Option<u8>>,
    pub(crate) errors: Vec<ErrorKind>,
    pub(crate) silent: Vec<bool>,
    pub(crate) unanswered_frames: usize,
    pub(crate) free_run_polls: usize,
    pub(crate) sends_before_stall: Option<usize>,
    pub(crate) failing_tag: Option<(Tag, ErrorKind)>,
    pub(crate) sent: Vec<(Tag, u64)>,
    pub(crate) synchronized: Vec<SynchronizeResponse>,
    pub(crate) misaligned_synchronizes: usize,
    queue: VecDeque<(Ipv6Addr, Vec<u8>)>,
}

impl Chain {
    fn new(units: usize) -> Self {
        Self {
            now_ns: 0,
            assigned: vec![None; units],
            errors: vec![ErrorKind::NoError; units],
            silent: vec![false; units],
            unanswered_frames: 0,
            free_run_polls: 0,
            sends_before_stall: None,
            failing_tag: None,
            sent: Vec::new(),
            synchronized: vec![SynchronizeResponse::new(0, 0); units],
            misaligned_synchronizes: 0,
            queue: VecDeque::new(),
        }
    }

    fn on_send(&mut self, dst: Ipv6Addr, tx: &[u8]) {
        let (header, body) = TixelHeader::read_from_prefix(tx).unwrap();
        let tag = header.tag();
        let units = self.assigned.len();
        let target = (0..units).position(|unit| unit_addr(unit) == dst);
        match tag {
            Tag::ResetId => self.assigned.iter_mut().for_each(|a| *a = None),
            Tag::Discover => {
                if let Some(unit) = self.assigned.iter().position(Option::is_none) {
                    self.reply(unit, header, &[]);
                }
            }
            Tag::AssignId => {
                let unit = target.unwrap();
                self.assigned[unit] = Some(body[0]);
                self.reply(unit, header, &[]);
            }
            Tag::UnblockDownstream => {
                let unit = target.unwrap();
                let flags = DownstreamFlagsResponse::new(unit + 1 < units);
                self.reply(unit, header, flags.as_bytes());
            }
            Tag::ReadUnitInfo => {
                for unit in 0..units {
                    if let Some(unit_id) = self.assigned[unit] {
                        let info = UnitInfoResponse::new(unit_id, true, false, false);
                        self.reply(unit, header, info.as_bytes());
                    }
                }
            }
            _ => {
                self.sent.push((tag, self.now_ns));
                if self.unanswered_frames > 0 {
                    self.unanswered_frames -= 1;
                    return;
                }
                let status;
                let mut synchronized = self.synchronized.clone();
                if tag == Tag::Synchronize && self.misaligned_synchronizes > 0 {
                    self.misaligned_synchronizes -= 1;
                    synchronized[units - 1].late_periods = 1;
                }
                let body = match tag {
                    Tag::ReadSyncStatus => {
                        status = self.sync_status();
                        status.as_bytes()
                    }
                    _ => body,
                };
                let targets: Vec<usize> = match target {
                    Some(unit) => vec![unit],
                    None if dst == ALL_NODES => (0..units).collect(),
                    None => Vec::new(),
                };
                for unit in targets {
                    if self.silent[unit] {
                        continue;
                    }
                    let mut reply = header;
                    reply.set_error(match self.failing_tag {
                        Some((failing, kind)) if failing == tag => kind,
                        _ => self.errors[unit],
                    });
                    let body = if tag == Tag::Synchronize {
                        synchronized[unit].as_bytes()
                    } else {
                        body
                    };
                    self.reply(unit, reply, body);
                }
            }
        }
    }

    fn reply(&mut self, unit: usize, header: TixelHeader, payload: &[u8]) {
        let frame = [header.as_bytes(), payload].concat();
        self.queue.push_back((unit_addr(unit), frame));
    }

    fn sync_status(&mut self) -> SyncStatus {
        let state = if self.free_run_polls > 0 {
            self.free_run_polls -= 1;
            SyncState::FreeRun
        } else {
            SyncState::Locked
        };
        SyncStatus {
            state,
            stopped_by_sync_loss: false,
            enable_late_periods: 0,
            enable_seq: 0,
            lock_streak: 0.into(),
            phase_err_ticks: 0.into(),
            pps_edge_count: 0.into(),
            holdover_seconds: 0.into(),
            sync_loss_stops: 0.into(),
            phc_sec: 0.into(),
            phc_ns: 0.into(),
            timed_enable_missed: 0.into(),
        }
    }
}

pub(crate) fn unit_addr(unit: usize) -> Ipv6Addr {
    Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0xff, 0xfe00, 3 + unit as u16)
}

#[derive(Clone)]
pub(crate) struct ChainTransport(pub(crate) Rc<RefCell<Chain>>);

impl Transport for ChainTransport {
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
        let mut chain = self.0.borrow_mut();
        chain.now_ns = chain.now_ns.max(deadline);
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
        poll_fn(move |_| {
            let mut chain = self.0.borrow_mut();
            match &mut chain.sends_before_stall {
                Some(0) => return Poll::Pending,
                Some(n) => *n -= 1,
                None => {}
            }
            chain.on_send(*dst.ip(), datagram);
            Poll::Ready(Ok(()))
        })
    }

    fn try_recv_from(
        &self,
        buf: &mut [u8],
    ) -> Result<Option<(usize, SocketAddrV6, u64)>, Infallible> {
        let mut chain = self.0.borrow_mut();
        let now = chain.now_ns;
        Ok(chain.queue.pop_front().map(|(src, frame)| {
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

pub(crate) fn geometry(units: usize) -> Geometry {
    Geometry::new((0..units).map(|_| Tixel::default()))
}

pub(crate) fn divide(n: u16) -> SamplingConfig {
    SamplingConfig::new(NonZeroU16::new(n).unwrap())
}

pub(crate) fn freq_1k() -> SamplingConfig {
    divide(40)
}

pub(crate) fn tags(frames: &Frames) -> Vec<Tag> {
    frames.iter().map(|f| f.datagrams()[0].tag).collect()
}

pub(crate) fn payload(frames: &Frames, frame: usize, device: usize) -> Vec<u8> {
    frames
        .frame(frame)
        .unwrap()
        .datagram_for(device)
        .payload()
        .to_vec()
}

pub(crate) fn foci_stm(points: &[ControlPoints], divider: u16) -> FociStm<'_> {
    FociStm {
        config: divide(divider),
        points,
        option: FociStmOption::default(),
    }
}

pub(crate) fn line(n: usize) -> Vec<ControlPoints> {
    (0..n).map(|i| point(i as f32, 0.0, 150.0)).collect()
}

pub(crate) fn point(x: f32, y: f32, z: f32) -> ControlPoints {
    ControlPoints::from(crate::Point3::new(x, y, z))
}
