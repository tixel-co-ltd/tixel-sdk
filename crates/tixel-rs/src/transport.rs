use alloc::boxed::Box;
use core::future::Future;
use core::net::SocketAddrV6;
use core::time::Duration;

pub type TransportError = Box<dyn core::error::Error + Send + Sync>;

pub trait Transport {
    type Instant: Copy;
    type Error: core::error::Error + Send + Sync + 'static;

    fn now(&self) -> Self::Instant;

    fn signed_nanos_between(earlier: Self::Instant, later: Self::Instant) -> i128;

    fn after(instant: Self::Instant, duration: Duration) -> Self::Instant;

    fn sleep_until(&self, deadline: Self::Instant) -> impl Future<Output = ()>;

    fn all_devices_dst(&self) -> SocketAddrV6;

    fn send_to(
        &self,
        dst: SocketAddrV6,
        datagram: &[u8],
    ) -> impl Future<Output = Result<(), Self::Error>>;

    #[expect(clippy::type_complexity)]
    fn try_recv_from(
        &self,
        buf: &mut [u8],
    ) -> Result<Option<(usize, SocketAddrV6, Self::Instant)>, Self::Error>;

    fn readable(&self) -> impl Future<Output = Result<(), Self::Error>>;
}
