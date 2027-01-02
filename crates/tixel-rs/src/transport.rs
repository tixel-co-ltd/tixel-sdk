use std::future::{Future, poll_fn};
use std::net::{Ipv6Addr, SocketAddrV6};
use std::pin::pin;
use std::string::ToString;
use std::task::Poll;
use std::time::Duration;

use bytes::{BufMut, BytesMut};
use tixel_firmware_protocol::ErrorKind;
use tixel_firmware_protocol::gateway::{LANES, TIXEL_UDP_PORT, Tag, TixelHeader};
use zerocopy::{FromBytes, IntoBytes};

use crate::command::ResponseError;
use crate::udp::NetworkError;

pub trait Transport {
    type Error: std::error::Error + Send + Sync + 'static;

    fn now(&self) -> Duration;

    fn sleep_until(&self, deadline: Duration) -> impl Future<Output = ()>;

    fn all_devices_dst(&self) -> SocketAddrV6;

    fn send_to(
        &self,
        dst: SocketAddrV6,
        datagram: &[u8],
    ) -> impl Future<Output = Result<(), Self::Error>>;

    fn recv_from(
        &self,
        buf: &mut [u8],
    ) -> impl Future<Output = Result<(usize, SocketAddrV6), Self::Error>>;
}

pub(crate) const RECV_BUFFER_BYTES: usize = 2048;
const TX_BUF_CAPACITY: usize = 1452;

pub(crate) fn build_frame(msg_id: u16, tag: Tag, fill: impl FnOnce(&mut BytesMut)) -> BytesMut {
    let mut buf = BytesMut::with_capacity(TX_BUF_CAPACITY);
    buf.put_slice(TixelHeader::new(msg_id, tag).as_bytes());
    let mut payload = buf.split_off(buf.len());
    fill(&mut payload);
    buf.unsplit(payload);
    buf
}

pub(crate) fn parse_frame<T: FromBytes>(
    bytes: &[u8],
) -> Option<(TixelHeader, Result<T, ResponseError>)> {
    let (header, payload) = TixelHeader::read_from_prefix(bytes).ok()?;
    let kind = header.error();
    match kind {
        ErrorKind::NoError => {
            let value = T::read_from_prefix(payload)
                .map(|(value, _)| value)
                .map_err(|_| ResponseError::InvalidResponse);
            Some((header, value))
        }
        e if e.is_uart_error() => {
            let n = LANES.min(payload.len());
            let lane_diag = payload[..n].iter().copied().map(ErrorKind::from).collect();
            Some((
                header,
                Err(ResponseError::RemoteUartError { kind: e, lane_diag }),
            ))
        }
        e => Some((header, Err(ResponseError::RemoteError(e)))),
    }
}

pub(crate) trait TransportExt: Transport {
    fn unicast_dst(&self, addr: Ipv6Addr) -> SocketAddrV6 {
        SocketAddrV6::new(addr, TIXEL_UDP_PORT, 0, self.all_devices_dst().scope_id())
    }

    async fn send(&self, dst: SocketAddrV6, frame: &[u8]) -> Result<(), NetworkError> {
        self.send_to(dst, frame)
            .await
            .map_err(|e| NetworkError::Io(e.to_string()))
    }

    async fn recv(
        &self,
        buf: &mut [u8; RECV_BUFFER_BYTES],
    ) -> Result<(usize, Ipv6Addr), NetworkError> {
        loop {
            match self
                .recv_from(buf)
                .await
                .map_err(|e| NetworkError::Io(e.to_string()))?
            {
                (len, _) if len >= RECV_BUFFER_BYTES => {
                    tracing::debug!("dropped a datagram that does not fit the receive buffer");
                }
                (len, src) => return Ok((len, *src.ip())),
            }
        }
    }

    async fn recv_until(
        &self,
        buf: &mut [u8; RECV_BUFFER_BYTES],
        deadline: Duration,
    ) -> Result<Option<(usize, Ipv6Addr)>, NetworkError> {
        let mut recv = pin!(self.recv(buf));
        let mut expired = pin!(self.sleep_until(deadline));
        poll_fn(|cx| {
            if let Poll::Ready(received) = recv.as_mut().poll(cx) {
                return Poll::Ready(received.map(Some));
            }
            expired.as_mut().poll(cx).map(|()| Ok(None))
        })
        .await
    }
}

impl<T: Transport> TransportExt for T {}
