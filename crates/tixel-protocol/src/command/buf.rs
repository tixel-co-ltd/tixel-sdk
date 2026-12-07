use zerocopy::{
    FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned,
    little_endian::{U16, U32},
};

/// Header of a chunked buffer write on the Tixel link (modulation buffer, pulse width table).
/// The chunk itself follows the header.
#[repr(C)]
#[derive(Clone, Copy, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned)]
pub struct WriteBufRequest {
    pub offset: U32,
    pub len: U16,
}

impl WriteBufRequest {
    pub fn new(offset: u32, len: u16) -> Self {
        Self {
            offset: offset.into(),
            len: len.into(),
        }
    }
}

/// The chunk size of a buffer write is bounded by what one UART packet can carry for the Array
/// Modules, and by the Ethernet MTU for the Gateway itself.
///
/// The Array bound is the 124-byte UART payload of older Array firmware minus the
/// `WriteBufRequest` header, so a new Gateway can still stage an update on an old Array.
pub const ARRAY_WRITE_BUF_MAX_CHUNK: usize = 118;
pub const GATEWAY_WRITE_BUF_MAX_CHUNK: usize = 240;

const _: () = assert!(core::mem::size_of::<WriteBufRequest>() == 6);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_array_chunk_plus_its_header_fits_one_uart_packet() {
        const UART_PACKET_PAYLOAD: usize = 144;
        assert!(
            ARRAY_WRITE_BUF_MAX_CHUNK + core::mem::size_of::<WriteBufRequest>()
                <= UART_PACKET_PAYLOAD
        );
    }
}
