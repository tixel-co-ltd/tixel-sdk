use alloc::string::ToString;
use core::future::poll_fn;
use core::net::{Ipv6Addr, SocketAddrV6};
use core::pin::pin;
use core::task::Poll;
use core::time::Duration;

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

fn transport_error(e: impl core::error::Error) -> UdpError {
    UdpError::Io(e.to_string())
}

pub(crate) trait Channel: Transport {
    fn unicast_dst(&self, addr: Ipv6Addr) -> SocketAddrV6 {
        SocketAddrV6::new(addr, TIXEL_UDP_PORT, 0, self.all_devices_dst().scope_id())
    }

    async fn send(&self, dst: SocketAddrV6, frame: &[u8]) -> Result<(), UdpError> {
        self.send_to(dst, frame).await.map_err(transport_error)
    }

    fn try_recv(
        &self,
        buf: &mut [u8; RECV_BUFFER_BYTES],
    ) -> Result<Option<(usize, Ipv6Addr)>, UdpError> {
        loop {
            match self.try_recv_from(buf).map_err(transport_error)? {
                Some((len, _, _)) if len >= RECV_BUFFER_BYTES => {
                    tracing::debug!("dropped a datagram that does not fit the receive buffer");
                }
                received => return Ok(received.map(|(len, src, _)| (len, *src.ip()))),
            }
        }
    }

    async fn readable_until(&self, deadline: Option<Self::Instant>) -> Result<bool, UdpError> {
        let Some(deadline) = deadline else {
            return self
                .readable()
                .await
                .map(|()| true)
                .map_err(transport_error);
        };
        let mut readable = pin!(self.readable());
        let mut expired = pin!(self.sleep_until(deadline));
        poll_fn(|cx| {
            if let Poll::Ready(ready) = readable.as_mut().poll(cx) {
                return Poll::Ready(ready.map(|()| true));
            }
            expired.as_mut().poll(cx).map(|()| Ok(false))
        })
        .await
        .map_err(transport_error)
    }

    async fn sleep(&self, duration: Duration) {
        self.sleep_until(Self::after(self.now(), duration)).await
    }
}

impl<T: Transport> Channel for T {}
