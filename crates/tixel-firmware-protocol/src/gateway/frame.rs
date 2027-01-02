use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout, Unaligned, little_endian::U16};

use crate::{ErrorKind, gateway::Tag};

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, FromBytes, IntoBytes, Immutable, KnownLayout, Unaligned,
)]
#[repr(C)]
pub struct TixelHeader {
    pub msg_id: U16,
    pub tag: u8,
    pub error: u8,
}

const _: () = assert!(core::mem::size_of::<TixelHeader>() == 4);

impl TixelHeader {
    pub fn new(msg_id: u16, tag: Tag) -> Self {
        Self {
            msg_id: U16::new(msg_id),
            tag: u8::from(tag),
            error: u8::from(ErrorKind::NoError),
        }
    }

    pub const fn msg_id(&self) -> u16 {
        self.msg_id.get()
    }

    pub fn tag(&self) -> Tag {
        Tag::from(self.tag)
    }

    pub fn error(&self) -> ErrorKind {
        ErrorKind::from(self.error)
    }

    pub fn set_error(&mut self, error: ErrorKind) {
        self.error = u8::from(error);
    }
}

#[derive(Debug, PartialEq, Eq, FromBytes, IntoBytes, Immutable, KnownLayout)]
#[repr(C)]
pub struct TixelFrame {
    pub header: TixelHeader,
    pub payload: [u8],
}
