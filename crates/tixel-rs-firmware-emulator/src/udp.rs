use std::future::poll_fn;
use std::io;
use std::net::{Ipv6Addr, SocketAddr, SocketAddrV6};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::Poll;
use std::time::{Duration, Instant};

use tokio::io::ReadBuf;
use tokio::net::UdpSocket;
use tokio::time::MissedTickBehavior;

use crate::chain::{Chain, Destination};
use crate::transport::WAVE_PERIOD;

const TICK_INTERVAL: Duration = Duration::from_millis(1);
const RECV_BUFFER_BYTES: usize = 2048;

pub struct UdpEmulator {
    chain: Arc<Mutex<Chain>>,
    all_nodes: UdpSocket,
    units: Vec<UdpSocket>,
}

impl UdpEmulator {
    pub async fn bind(units: usize, port: u16) -> io::Result<Self> {
        let localhost = |port| SocketAddrV6::new(Ipv6Addr::LOCALHOST, port, 0, 0);
        let all_nodes = UdpSocket::bind(localhost(port)).await?;
        let mut sockets = Vec::with_capacity(units);
        for _ in 0..units {
            sockets.push(UdpSocket::bind(localhost(0)).await?);
        }
        Ok(Self {
            chain: Arc::new(Mutex::new(Chain::new(units))),
            all_nodes,
            units: sockets,
        })
    }

    #[must_use]
    pub fn chain(&self) -> Arc<Mutex<Chain>> {
        self.chain.clone()
    }

    pub fn port(&self) -> io::Result<u16> {
        Ok(self.all_nodes.local_addr()?.port())
    }

    pub fn unit_ports(&self) -> io::Result<Vec<u16>> {
        self.units
            .iter()
            .map(|socket| Ok(socket.local_addr()?.port()))
            .collect()
    }

    pub async fn run(&self) -> io::Result<()> {
        let started = Instant::now();
        let mut ticked = 0u128;
        let mut interval = tokio::time::interval(TICK_INTERVAL);
        interval.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let max_batch = TICK_INTERVAL.as_nanos() / WAVE_PERIOD.as_nanos();
        let mut buf = [0u8; RECV_BUFFER_BYTES];
        loop {
            let received = poll_fn(|cx| {
                let sockets = std::iter::once((Destination::All, &self.all_nodes)).chain(
                    self.units
                        .iter()
                        .enumerate()
                        .map(|(unit, socket)| (Destination::Unit(unit), socket)),
                );
                for (dst, socket) in sockets {
                    let mut read = ReadBuf::new(&mut buf);
                    if let Poll::Ready(result) = socket.poll_recv_from(cx, &mut read) {
                        let len = read.filled().len();
                        return Poll::Ready(Some(result.map(|src| (dst, len, src))));
                    }
                }
                interval.poll_tick(cx).map(|_| None)
            })
            .await;
            match received {
                None => {
                    let due = started.elapsed().as_nanos() / WAVE_PERIOD.as_nanos();
                    ticked = ticked.max(due.saturating_sub(max_batch));
                    let mut chain = self.chain.lock().unwrap_or_else(PoisonError::into_inner);
                    while ticked < due {
                        chain.tick();
                        ticked += 1;
                    }
                }
                Some(Ok((dst, len, src))) => self.respond(dst, &buf[..len], src).await?,
                Some(Err(e))
                    if matches!(
                        e.kind(),
                        io::ErrorKind::ConnectionReset | io::ErrorKind::ConnectionRefused
                    ) => {}
                Some(Err(e)) => return Err(e),
            }
        }
    }

    async fn respond(&self, dst: Destination, datagram: &[u8], src: SocketAddr) -> io::Result<()> {
        let replies = self
            .chain
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .handle(dst, datagram);
        for (unit, reply) in replies {
            match self.units[unit].send_to(&reply, src).await {
                Err(e)
                    if !matches!(
                        e.kind(),
                        io::ErrorKind::ConnectionReset | io::ErrorKind::ConnectionRefused
                    ) =>
                {
                    return Err(e);
                }
                _ => {}
            }
        }
        Ok(())
    }
}
