use std::cell::RefCell;
use std::collections::VecDeque;
use std::convert::Infallible;
use std::future::{Future, poll_fn, ready};
use std::net::{Ipv6Addr, SocketAddrV6};
use std::rc::Rc;
use std::task::Poll;
use std::time::Duration;

use tixel_protocol::{DownstreamFlagsResponse, UnitInfoResponse};
use tixel_rs_core::geometry::{Geometry, Tixel};
use tixel_rs_core::protocol::{ALL_NODES, ErrorKind, TIXEL_UDP_PORT, Tag, TixelHeader};
use zerocopy::{FromBytes, IntoBytes};

use crate::controller::Controller;
use crate::transport::Transport;
use crate::udp::TransportOption;

pub(crate) struct Chain {
    pub(crate) now_ns: u64,
    assigned: Vec<Option<u8>>,
    pub(crate) errors: Vec<ErrorKind>,
    pub(crate) silent: Vec<bool>,
    pub(crate) unanswered_frames: usize,
    pub(crate) sent: Vec<(Tag, u64)>,
    queue: VecDeque<(Ipv6Addr, Vec<u8>)>,
}

pub(crate) fn unit_addr(unit: usize) -> Ipv6Addr {
    Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0xff, 0xfe00, 3 + unit as u16)
}

impl Chain {
    fn new(units: usize) -> Self {
        Self {
            now_ns: 0,
            assigned: vec![None; units],
            errors: vec![ErrorKind::NoError; units],
            silent: vec![false; units],
            unanswered_frames: 0,
            sent: Vec::new(),
            queue: VecDeque::new(),
        }
    }

    fn reply(&mut self, unit: usize, header: TixelHeader, payload: &[u8]) {
        let frame = [header.as_bytes(), payload].concat();
        self.queue.push_back((unit_addr(unit), frame));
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
                        let info = UnitInfoResponse::new(unit_id, true, false, false, 0);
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
                    reply.set_error(self.errors[unit]);
                    self.reply(unit, reply, body);
                }
            }
        }
    }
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
        self.0.borrow_mut().on_send(*dst.ip(), datagram);
        ready(Ok(()))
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

pub(crate) async fn open_chain(
    units: usize,
    max_inflight: usize,
) -> (Controller<ChainTransport>, Rc<RefCell<Chain>>) {
    let chain = Rc::new(RefCell::new(Chain::new(units)));
    let option = TransportOption {
        max_inflight,
        init_arrays_on_open: false,
        ..TransportOption::default()
    };
    let geometry = Geometry::new(vec![Tixel::default(); units]);
    let controller = Controller::open_with(&geometry, ChainTransport(chain.clone()), &option)
        .await
        .unwrap();
    (controller, chain)
}
