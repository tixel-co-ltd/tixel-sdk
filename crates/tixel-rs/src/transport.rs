use std::boxed::Box;
use std::future::Future;
use std::net::SocketAddrV6;
use std::time::Duration;

pub type TransportError = Box<dyn std::error::Error + Send + Sync>;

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
