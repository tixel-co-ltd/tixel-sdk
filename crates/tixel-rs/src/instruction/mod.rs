mod error;
mod instructions;
mod rx;

use bytes::BytesMut;
pub use error::HalError;
pub use instructions::*;
pub use rx::RxFrame;

use tixel_rs_core::protocol::ErrorKind;

pub trait Response: Unpin {
    type Output;
    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError>;
}

impl Response for () {
    type Output = ();

    fn deserialize(&mut self, _frame: RxFrame) -> Result<Self::Output, HalError> {
        Ok(())
    }
}

pub trait Instruction {
    type Response: Response;

    fn tag() -> Tag;
    fn serialize(&self, buf: &mut BytesMut);
    fn create_response(&self) -> Self::Response;
}

pub struct Ack;

impl Response for Ack {
    type Output = ();

    fn deserialize(&mut self, frame: RxFrame) -> Result<Self::Output, HalError> {
        check_response_error(&frame)
    }
}

pub fn check_response_error(frame: &RxFrame) -> Result<(), HalError> {
    let kind = frame.header.error();
    match kind {
        ErrorKind::NoError => Ok(()),
        e if e.is_uart_error() => {
            let n = LANES_PER_UNIT.min(frame.payload.len());
            let lane_diag = frame.payload[..n]
                .iter()
                .copied()
                .map(ErrorKind::from)
                .collect();
            Err(HalError::RemoteUartError { kind: e, lane_diag })
        }
        e => Err(HalError::RemoteError(e)),
    }
}
