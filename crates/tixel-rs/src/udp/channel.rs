use std::future::poll_fn;
use std::net::{Ipv6Addr, SocketAddrV6};
use std::pin::pin;
use std::string::ToString;
use std::task::Poll;
use std::time::Duration;

use bytes::{BufMut, BytesMut};
use tixel_rs_core::protocol::{TIXEL_UDP_PORT, Tag, TixelHeader};
use zerocopy::IntoBytes;

use crate::transport::Transport;

use super::UdpError;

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

fn transport_error(e: impl std::error::Error) -> UdpError {
    UdpError::Io(e.to_string())
}

pub(crate) trait Channel: Transport {
    fn unicast_dst(&self, addr: Ipv6Addr) -> SocketAddrV6 {
        SocketAddrV6::new(addr, TIXEL_UDP_PORT, 0, self.all_devices_dst().scope_id())
    }

    async fn send(&self, dst: SocketAddrV6, frame: &[u8]) -> Result<(), UdpError> {
        self.send_to(dst, frame).await.map_err(transport_error)
    }

    async fn recv(&self, buf: &mut [u8; RECV_BUFFER_BYTES]) -> Result<(usize, Ipv6Addr), UdpError> {
        loop {
            match self.recv_from(buf).await.map_err(transport_error)? {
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
    ) -> Result<Option<(usize, Ipv6Addr)>, UdpError> {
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

    async fn sleep(&self, duration: Duration) {
        self.sleep_until(self.now() + duration).await
    }
}

impl<T: Transport> Channel for T {}
