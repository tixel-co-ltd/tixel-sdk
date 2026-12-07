use alloc::string::ToString;
use core::net::{Ipv6Addr, SocketAddrV6};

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

pub(crate) struct Channel<T> {
    transport: T,
}

impl<T: Transport> Channel<T> {
    pub(crate) fn new(transport: T) -> Self {
        Self { transport }
    }

    pub(crate) fn transport(&self) -> &T {
        &self.transport
    }

    #[cfg(feature = "std")]
    pub(crate) fn into_transport(self) -> T {
        self.transport
    }

    pub(crate) fn all_nodes(&self) -> SocketAddrV6 {
        self.transport.all_devices_dst()
    }

    pub(crate) fn unicast_dst(&self, addr: Ipv6Addr) -> SocketAddrV6 {
        SocketAddrV6::new(addr, TIXEL_UDP_PORT, 0, self.all_nodes().scope_id())
    }

    pub(crate) async fn send(&self, dst: SocketAddrV6, frame: &[u8]) -> Result<(), UdpError> {
        self.transport
            .send_to(dst, frame)
            .await
            .map_err(transport_error)
    }

    pub(crate) fn try_recv(
        &self,
        buf: &mut [u8; RECV_BUFFER_BYTES],
    ) -> Result<Option<(usize, Ipv6Addr)>, UdpError> {
        loop {
            match self.transport.try_recv_from(buf).map_err(transport_error)? {
                Some((len, _, _)) if len >= RECV_BUFFER_BYTES => {
                    tracing::debug!("dropped a datagram that does not fit the receive buffer");
                }
                received => return Ok(received.map(|(len, src, _)| (len, *src.ip()))),
            }
        }
    }

    pub(crate) async fn readable_until(
        &self,
        deadline: Option<T::Instant>,
    ) -> Result<bool, UdpError> {
        match deadline {
            Some(deadline) => self.transport.readable_until(deadline).await,
            None => self.transport.readable().await.map(|()| true),
        }
        .map_err(transport_error)
    }
}
