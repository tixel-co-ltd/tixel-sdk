use std::io;
use std::net::{Ipv6Addr, SocketAddr, SocketAddrV6};
use std::num::NonZeroUsize;
use std::time::{Duration, Instant};

use socket2::{Domain, Protocol, Socket, Type};
use tixel_rs_core::protocol::{ALL_NODES, TIXEL_UDP_PORT};
use tokio::net::UdpSocket;

use crate::transport::Transport;

const RECV_BUFFER_SIZE: usize = 4 << 20;

pub struct TokioUdpTransport {
    socket: UdpSocket,
    all_nodes: SocketAddrV6,
    loopback: Option<u16>,
}

const LOOPBACK_UNIT_PREFIX: [u16; 7] = [0xfe80, 0, 0, 0, 0, 0x00ff, 0xfe00];

fn loopback_unit_addr(port: u16) -> Ipv6Addr {
    let [a, b, c, d, e, f, g] = LOOPBACK_UNIT_PREFIX;
    Ipv6Addr::new(a, b, c, d, e, f, g, port)
}

fn loopback_unit_port(addr: &Ipv6Addr) -> Option<u16> {
    let segments = addr.segments();
    (segments[..7] == LOOPBACK_UNIT_PREFIX).then_some(segments[7])
}

fn socket(send_buffer_bytes: Option<NonZeroUsize>) -> io::Result<Socket> {
    let socket = Socket::new(Domain::IPV6, Type::DGRAM, Some(Protocol::UDP))?;
    socket.set_only_v6(true)?;
    socket.set_recv_buffer_size(RECV_BUFFER_SIZE)?;
    socket.set_nonblocking(true)?;
    if let Some(bytes) = send_buffer_bytes {
        socket.set_send_buffer_size(bytes.get())?;
        tracing::debug!(
            requested = bytes,
            granted = socket.send_buffer_size()?,
            "send buffer set"
        );
    }
    Ok(socket)
}

impl TokioUdpTransport {
    pub(crate) fn open(scope_id: u32, send_buffer_bytes: Option<NonZeroUsize>) -> io::Result<Self> {
        let socket = socket(send_buffer_bytes)?;
        socket.set_multicast_if_v6(scope_id)?;
        socket.set_multicast_hops_v6(1)?;
        socket.bind(&SocketAddr::from(SocketAddrV6::new(Ipv6Addr::UNSPECIFIED, 0, 0, 0)).into())?;
        Ok(Self {
            socket: UdpSocket::from_std(socket.into())?,
            all_nodes: SocketAddrV6::new(ALL_NODES, TIXEL_UDP_PORT, 0, scope_id),
            loopback: None,
        })
    }

    pub(crate) fn open_loopback(
        port: u16,
        send_buffer_bytes: Option<NonZeroUsize>,
    ) -> io::Result<Self> {
        let socket = socket(send_buffer_bytes)?;
        socket.bind(&SocketAddr::from(SocketAddrV6::new(Ipv6Addr::LOCALHOST, 0, 0, 0)).into())?;
        Ok(Self {
            socket: UdpSocket::from_std(socket.into())?,
            all_nodes: SocketAddrV6::new(ALL_NODES, TIXEL_UDP_PORT, 0, 0),
            loopback: Some(port),
        })
    }

    fn wire_dst(&self, dst: SocketAddrV6) -> SocketAddrV6 {
        let Some(all_nodes_port) = self.loopback else {
            return dst;
        };
        let port = match loopback_unit_port(dst.ip()) {
            Some(port) => port,
            None if *dst.ip() == ALL_NODES => all_nodes_port,
            None => return dst,
        };
        SocketAddrV6::new(Ipv6Addr::LOCALHOST, port, 0, 0)
    }

    fn unit_src(&self, src: SocketAddrV6) -> SocketAddrV6 {
        match self.loopback {
            Some(_) if *src.ip() == Ipv6Addr::LOCALHOST => {
                SocketAddrV6::new(loopback_unit_addr(src.port()), TIXEL_UDP_PORT, 0, 0)
            }
            _ => src,
        }
    }

    fn try_send(&self, dst: SocketAddrV6, datagram: &[u8]) -> io::Result<()> {
        let dst = self.wire_dst(dst);
        let mut pending_error_of_earlier_datagram_consumed = false;
        loop {
            match self.socket.try_send_to(datagram, dst.into()) {
                Ok(_) => return Ok(()),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e)
                    if e.kind() != io::ErrorKind::WouldBlock
                        && !pending_error_of_earlier_datagram_consumed =>
                {
                    pending_error_of_earlier_datagram_consumed = true;
                }
                Err(e) => return Err(e),
            }
        }
    }
}

impl Transport for TokioUdpTransport {
    type Instant = Instant;
    type Error = io::Error;

    fn now(&self) -> Instant {
        Instant::now()
    }

    fn signed_nanos_between(earlier: Instant, later: Instant) -> i128 {
        let ns = |d: Duration| i128::try_from(d.as_nanos()).unwrap_or(i128::MAX);
        match later.checked_duration_since(earlier) {
            Some(after) => ns(after),
            None => -ns(earlier.duration_since(later)),
        }
    }

    fn after(instant: Instant, duration: Duration) -> Instant {
        instant + duration
    }

    async fn sleep_until(&self, deadline: Instant) {
        tokio::time::sleep_until(deadline.into()).await;
    }

    fn all_devices_dst(&self) -> SocketAddrV6 {
        self.all_nodes
    }

    async fn send_to(&self, dst: SocketAddrV6, datagram: &[u8]) -> Result<(), io::Error> {
        loop {
            match self.try_send(dst, datagram) {
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => self.socket.writable().await?,
                sent => return sent,
            }
        }
    }

    fn try_recv_from(
        &self,
        buf: &mut [u8],
    ) -> Result<Option<(usize, SocketAddrV6, Instant)>, io::Error> {
        loop {
            match self.socket.try_recv_from(buf) {
                Ok((len, SocketAddr::V6(src))) => {
                    return Ok(Some((len, self.unit_src(src), Instant::now())));
                }
                Ok(_) => {}
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(None),
                Err(e) => return Err(e),
            }
        }
    }

    async fn readable(&self) -> Result<(), io::Error> {
        self.socket.readable().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loopback_unit_address_round_trips_through_its_port() {
        assert_eq!(loopback_unit_port(&loopback_unit_addr(40123)), Some(40123));
        assert_eq!(loopback_unit_port(&ALL_NODES), None);
    }

    #[tokio::test]
    async fn the_loopback_transport_maps_units_to_ports_on_localhost() {
        let transport = TokioUdpTransport::open_loopback(34997, None).unwrap();
        let unit = SocketAddrV6::new(loopback_unit_addr(40123), TIXEL_UDP_PORT, 0, 0);

        assert_eq!(
            transport.wire_dst(transport.all_devices_dst()),
            SocketAddrV6::new(Ipv6Addr::LOCALHOST, 34997, 0, 0)
        );
        assert_eq!(
            transport.wire_dst(unit),
            SocketAddrV6::new(Ipv6Addr::LOCALHOST, 40123, 0, 0)
        );
        assert_eq!(
            transport.unit_src(SocketAddrV6::new(Ipv6Addr::LOCALHOST, 40123, 0, 0)),
            unit
        );
    }
}
