use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::future::{Future, poll_fn, ready};
use std::net::{Ipv6Addr, SocketAddrV6};
use std::pin::{Pin, pin};
use std::rc::Rc;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use tixel_protocol::{
    ALL_NODES, DownstreamFlagsResponse, SyncState, SyncStatus, SynchronizeResponse, TIXEL_UDP_PORT,
    Tag, TixelHeader, UnitInfoResponse,
};
use tixel_rs::commands::Pattern;
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::{Controller, Error, Transport, UdpError};
use zerocopy::{FromBytes, IntoBytes};

const UNIT: Ipv6Addr = Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0xff, 0xfe00, 1);

#[derive(Default)]
struct OneUnitLoopback {
    now_ns: Cell<u64>,
    replies: RefCell<VecDeque<Vec<u8>>>,
    free_run_polls: Rc<Cell<u32>>,
}

impl Transport for OneUnitLoopback {
    type Error = std::convert::Infallible;

    fn now(&self) -> Duration {
        Duration::from_nanos(self.now_ns.get())
    }

    fn sleep_until(&self, deadline: Duration) -> impl Future<Output = ()> {
        let deadline = u64::try_from(deadline.as_nanos()).unwrap();
        let mut yielded = false;
        poll_fn(move |cx| {
            self.now_ns.set(self.now_ns.get().max(deadline));
            if yielded {
                Poll::Ready(())
            } else {
                yielded = true;
                cx.waker().wake_by_ref();
                Poll::Pending
            }
        })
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
            Tag::Synchronize => SynchronizeResponse::new(0, 0).as_bytes().to_vec(),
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
            .as_bytes()
            .to_vec(),
            _ => Vec::new(),
        };
        self.replies
            .borrow_mut()
            .push_back([header.as_bytes(), &body].concat());
        ready(Ok(()))
    }

    fn recv_from(
        &self,
        buf: &mut [u8],
    ) -> impl Future<Output = Result<(usize, SocketAddrV6), Self::Error>> {
        poll_fn(move |_| match self.replies.borrow_mut().pop_front() {
            Some(reply) => {
                buf[..reply.len()].copy_from_slice(&reply);
                Poll::Ready(Ok((
                    reply.len(),
                    SocketAddrV6::new(UNIT, TIXEL_UDP_PORT, 0, 0),
                )))
            }
            None => Poll::Pending,
        })
    }
}

fn run_to_completion<F: Future>(future: F) -> F::Output {
    run_beside(pin!(core::future::pending::<()>()), future)
}

fn run_beside<F: Future>(mut receiver: Pin<&mut impl Future<Output = ()>>, future: F) -> F::Output {
    let mut future = pin!(future);
    let mut cx = Context::from_waker(Waker::noop());
    for _ in 0..1000 {
        if let Poll::Ready(output) = future.as_mut().poll(&mut cx) {
            return output;
        }
        let _ = receiver.as_mut().poll(&mut cx);
    }
    panic!("the future made no progress without a runtime");
}

#[test]
fn a_controller_runs_on_a_user_transport_without_a_runtime() {
    let geometry = Geometry::new(vec![Tixel::default()]);
    let transport = OneUnitLoopback::default();

    let (controller, receiver) =
        run_to_completion(Controller::open_with(&geometry, transport)).unwrap();
    let mut receiver = pin!(receiver.run(None));
    run_beside(receiver.as_mut(), controller.init()).unwrap();
    let phases = geometry.phase_buffer();
    let intensities = geometry.intensity_buffer();
    run_beside(
        receiver.as_mut(),
        controller.send(Pattern::new(&phases, &intensities)),
    )
    .unwrap();

    assert_eq!(controller.units().len(), 1);
    assert_eq!(controller.units()[0].addr, UNIT);
    let stats = run_beside(receiver.as_mut(), controller.stats()).unwrap();
    assert_eq!(stats[0].device_errors, 0);
}

#[tokio::test(start_paused = true)]
async fn open_waits_until_every_unit_locks_to_ptp() {
    let geometry = Geometry::new(vec![Tixel::default()]);
    let transport = OneUnitLoopback::default();
    let free_run_polls = Rc::clone(&transport.free_run_polls);
    free_run_polls.set(3);

    let (controller, receiver) = Controller::open_with(&geometry, transport).await.unwrap();
    tokio::select! {
        () = receiver.run(None) => unreachable!(),
        result = controller.init() => result.unwrap(),
    }

    assert_eq!(free_run_polls.get(), 0);
}

#[test]
fn a_geometry_that_does_not_match_the_chain_is_rejected() {
    let geometry = Geometry::new(vec![Tixel::default(); 2]);

    let opened = run_to_completion(Controller::open_with(&geometry, OneUnitLoopback::default()));

    assert!(matches!(
        opened,
        Err(Error::Network(UdpError::DeviceCountMismatch {
            expected: 2,
            found: 1
        }))
    ));
}
