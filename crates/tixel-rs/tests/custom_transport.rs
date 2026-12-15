use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::future::{Future, poll_fn, ready};
use std::net::{Ipv6Addr, SocketAddrV6};
use std::pin::pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use tixel_protocol::{
    ALL_NODES, DownstreamFlagsResponse, SyncState, SyncStatus, TIXEL_UDP_PORT, Tag, TixelHeader,
    UnitInfoResponse,
};
use tixel_rs::commands::Pattern;
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::{Controller, Error, Transport, TransportOption, UdpError};
use zerocopy::{FromBytes, IntoBytes};

const UNIT: Ipv6Addr = Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0xff, 0xfe00, 1);

#[derive(Default)]
struct OneUnitLoopback {
    now_ns: Cell<u64>,
    replies: RefCell<VecDeque<Vec<u8>>>,
    free_run_polls: Rc<Cell<u32>>,
    enable_seq: Cell<u8>,
}

impl Transport for OneUnitLoopback {
    type Instant = u64;
    type Error = std::convert::Infallible;

    fn now(&self) -> u64 {
        self.now_ns.get()
    }

    fn signed_nanos_between(earlier: u64, later: u64) -> i128 {
        i128::from(later) - i128::from(earlier)
    }

    fn after(instant: u64, duration: Duration) -> u64 {
        instant + u64::try_from(duration.as_nanos()).unwrap()
    }

    fn sleep_until(&self, deadline: u64) -> impl Future<Output = ()> {
        self.now_ns.set(self.now_ns.get().max(deadline));
        ready(())
    }

    fn all_devices_dst(&self) -> SocketAddrV6 {
        SocketAddrV6::new(ALL_NODES, TIXEL_UDP_PORT, 0, 0)
    }

    fn send_to(
        &self,
        _dst: SocketAddrV6,
        datagram: &[u8],
    ) -> impl Future<Output = Result<(), Self::Error>> {
        let (header, _) = TixelHeader::read_from_prefix(datagram).unwrap();
        let body = match header.tag() {
            Tag::UnblockDownstream => DownstreamFlagsResponse::new(false).as_bytes().to_vec(),
            Tag::ReadUnitInfo => UnitInfoResponse::new(0, false, false, false)
                .as_bytes()
                .to_vec(),
            Tag::EnableSync => {
                self.enable_seq.set(self.enable_seq.get().wrapping_add(1));
                Vec::new()
            }
            Tag::ReadSyncStatus => SyncStatus {
                state: match self.free_run_polls.get() {
                    0 => SyncState::Locked,
                    n => {
                        self.free_run_polls.set(n - 1);
                        SyncState::FreeRun
                    }
                },
                stopped_by_sync_loss: false,
                enable_late_periods: 0,
                enable_seq: self.enable_seq.get(),
                lock_streak: 0.into(),
                phase_err_ticks: 0.into(),
                pps_edge_count: 0.into(),
                holdover_seconds: 0.into(),
                sync_loss_stops: 0.into(),
                phc_sec: 0.into(),
                phc_ns: 0.into(),
                timed_enable_missed: 0.into(),
            }
            .as_bytes()
            .to_vec(),
            _ => Vec::new(),
        };
        self.replies
            .borrow_mut()
            .push_back([header.as_bytes(), &body].concat());
        ready(Ok(()))
    }

    fn try_recv_from(
        &self,
        buf: &mut [u8],
    ) -> Result<Option<(usize, SocketAddrV6, u64)>, Self::Error> {
        Ok(self.replies.borrow_mut().pop_front().map(|reply| {
            buf[..reply.len()].copy_from_slice(&reply);
            (
                reply.len(),
                SocketAddrV6::new(UNIT, TIXEL_UDP_PORT, 0, 0),
                self.now_ns.get(),
            )
        }))
    }

    async fn readable(&self) -> Result<(), Self::Error> {
        poll_fn(|_| {
            if self.replies.borrow().is_empty() {
                Poll::Pending
            } else {
                Poll::Ready(Ok(()))
            }
        })
        .await
    }
}

fn run_to_completion<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let mut cx = Context::from_waker(Waker::noop());
    for _ in 0..1000 {
        if let Poll::Ready(output) = future.as_mut().poll(&mut cx) {
            return output;
        }
    }
    panic!("the future made no progress without a runtime");
}

#[test]
fn a_controller_runs_on_a_user_transport_without_a_runtime() {
    let geometry = Geometry::new(vec![Tixel::default()]);
    let transport = OneUnitLoopback::default();

    let controller = run_to_completion(Controller::open_with(
        &geometry,
        transport,
        &TransportOption::default(),
    ))
    .unwrap();
    let phases = geometry.phase_buffer();
    let intensities = geometry.intensity_buffer();
    run_to_completion(async {
        controller
            .send(Pattern::new(&phases, &intensities))
            .await?
            .await
    })
    .unwrap();

    assert_eq!(controller.units().len(), 1);
    assert_eq!(controller.units()[0].addr, UNIT);
    assert_eq!(controller.stats()[0].timeouts, 0);
}

#[test]
fn open_waits_until_every_unit_locks_to_ptp() {
    let geometry = Geometry::new(vec![Tixel::default()]);
    let transport = OneUnitLoopback::default();
    let free_run_polls = Rc::clone(&transport.free_run_polls);
    free_run_polls.set(3);

    run_to_completion(Controller::open_with(
        &geometry,
        transport,
        &TransportOption::default(),
    ))
    .unwrap();

    assert_eq!(free_run_polls.get(), 0);
}

#[test]
fn a_geometry_that_does_not_match_the_chain_is_rejected() {
    let geometry = Geometry::new(vec![Tixel::default(); 2]);

    let opened = run_to_completion(Controller::open_with(
        &geometry,
        OneUnitLoopback::default(),
        &TransportOption::default(),
    ));

    assert!(matches!(
        opened,
        Err(Error::Network(UdpError::DeviceCountMismatch {
            expected: 2,
            found: 1
        }))
    ));
}
