use core::net::Ipv6Addr;

use bytes::Bytes;
use tixel_rs_core::protocol::TixelHeader;

#[derive(Debug)]
pub struct RxFrame {
    pub src_addr: Ipv6Addr,
    pub header: TixelHeader,
    pub payload: Bytes,
}
