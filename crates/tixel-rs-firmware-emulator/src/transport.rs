use std::collections::VecDeque;
use std::convert::Infallible;
use std::future::{Future, poll_fn, ready};
use std::net::{Ipv6Addr, SocketAddrV6};
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::Poll;
use std::time::Duration;

use tixel_protocol::{ALL_NODES, TIXEL_UDP_PORT};
use tixel_rs::Transport;

use crate::chain::{Chain, Destination};

pub const WAVE_PERIOD: Duration = Duration::from_micros(25);

#[must_use]
pub const fn unit_addr(unit: usize) -> Ipv6Addr {
    Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0x00ff, 0xfe00, unit as u16 + 1)
}

type Observer = Box<dyn FnMut(&Chain) + Send>;

struct State {
    chain: Chain,
    now_ns: u64,
    ticked_ns: u64,
    queue: VecDeque<(usize, Vec<u8>)>,
    observer: Option<Observer>,
}

impl State {
    fn advance_to(&mut self, deadline_ns: u64, on_wave: &mut impl FnMut(&Chain)) {
        self.now_ns = self.now_ns.max(deadline_ns);
        let wave_ns = WAVE_PERIOD.as_nanos() as u64;
        while self.now_ns - self.ticked_ns >= wave_ns {
            self.chain.tick();
            self.ticked_ns += wave_ns;
            on_wave(&self.chain);
            if let Some(observer) = &mut self.observer {
                observer(&self.chain);
            }
        }
    }
}

#[derive(Clone)]
pub struct EmulatorTransport {
    state: Arc<Mutex<State>>,
}

impl EmulatorTransport {
    #[must_use]
    pub fn new(units: usize) -> Self {
        Self {
            state: Arc::new(Mutex::new(State {
                chain: Chain::new(units),
                now_ns: 0,
                ticked_ns: 0,
                queue: VecDeque::new(),
                observer: None,
            })),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn with_chain<R>(&self, f: impl FnOnce(&mut Chain) -> R) -> R {
        f(&mut self.state().chain)
    }

    pub fn observe(&self, observer: impl FnMut(&Chain) + Send + 'static) {
        self.state().observer = Some(Box::new(observer));
    }

    pub fn advance(&self, duration: Duration, mut on_wave: impl FnMut(&Chain)) {
        let mut state = self.state();
        let deadline = state.now_ns + duration.as_nanos() as u64;
        state.advance_to(deadline, &mut on_wave);
    }
}

impl Transport for EmulatorTransport {
    type Instant = u64;
    type Error = Infallible;

    fn now(&self) -> u64 {
        self.state().now_ns
    }

    fn signed_nanos_between(earlier: u64, later: u64) -> i128 {
        i128::from(later) - i128::from(earlier)
    }

    fn after(instant: u64, duration: Duration) -> u64 {
        instant.saturating_add(u64::try_from(duration.as_nanos()).unwrap_or(u64::MAX))
    }

    fn sleep_until(&self, deadline: u64) -> impl Future<Output = ()> {
        self.state().advance_to(deadline, &mut |_| {});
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
        let mut state = self.state();
        let units = state.chain.units().len();
        let dst = if *dst.ip() == ALL_NODES {
            Some(Destination::All)
        } else {
            (0..units)
                .find(|&unit| unit_addr(unit) == *dst.ip())
                .map(Destination::Unit)
        };
        if let Some(dst) = dst {
            let replies = state.chain.handle(dst, datagram);
            state.queue.extend(replies);
        }
        ready(Ok(()))
    }

    fn try_recv_from(
        &self,
        buf: &mut [u8],
    ) -> Result<Option<(usize, SocketAddrV6, u64)>, Infallible> {
        let mut state = self.state();
        let now = state.now_ns;
        Ok(state.queue.pop_front().map(|(unit, frame)| {
            let len = frame.len().min(buf.len());
            buf[..len].copy_from_slice(&frame[..len]);
            (
                frame.len(),
                SocketAddrV6::new(unit_addr(unit), TIXEL_UDP_PORT, 0, 0),
                now,
            )
        }))
    }

    async fn readable(&self) -> Result<(), Infallible> {
        poll_fn(|_| {
            if self.state().queue.is_empty() {
                Poll::Pending
            } else {
                Poll::Ready(Ok(()))
            }
        })
        .await
    }
}
