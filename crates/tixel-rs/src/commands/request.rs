use alloc::vec::Vec;

use crate::commands::Command;
use crate::datagram::Expansion;
use crate::error::{Error, convert_hal};
use crate::instruction::{Instruction, Response, RxFrame, check_response_error};

#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be passed to `send`",
    label = "not a command or a request"
)]
pub trait Request {
    type Output;
    type Reply;

    #[doc(hidden)]
    fn expand(
        self,
        expansion: &mut Expansion<'_>,
    ) -> Result<impl Decode<Self::Reply> + use<Self>, Error>;

    #[doc(hidden)]
    fn gather(replies: Vec<Self::Reply>) -> Result<Self::Output, Error>;
}

#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be sent to every device at once",
    label = "send it to one device with `controller.device(i).send(..)`"
)]
pub trait ToAll: Request {}

#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be sent to a single device",
    label = "send it to every device with `controller.send(..)`"
)]
pub trait ToOne: Request {}

#[doc(hidden)]
pub trait Decode<R>: FnMut(usize, Vec<RxFrame>) -> Result<R, Error> {}

impl<R, F: FnMut(usize, Vec<RxFrame>) -> Result<R, Error>> Decode<R> for F {}

impl<C: Command> Request for C {
    type Output = ();
    type Reply = ();

    fn expand(self, expansion: &mut Expansion<'_>) -> Result<impl Decode<()> + use<C>, Error> {
        expansion.push(self)?;
        Ok(check_all)
    }

    fn gather(_: Vec<()>) -> Result<(), Error> {
        Ok(())
    }
}

impl<C: Command> ToAll for C {}

impl<C: Command> ToOne for C {}

pub(crate) fn check_all(device: usize, frames: Vec<RxFrame>) -> Result<(), Error> {
    frames
        .iter()
        .try_for_each(|frame| check_response_error(frame).map_err(|e| convert_hal(device, e)))
}

pub(crate) fn exactly<const N: usize>(frames: Vec<RxFrame>) -> Result<[RxFrame; N], Error> {
    <[RxFrame; N]>::try_from(frames).map_err(|_| Error::InvalidResponse)
}

pub(crate) fn decode<I: Instruction>(
    device: usize,
    instruction: &I,
    frame: RxFrame,
) -> Result<<I::Response as Response>::Output, Error> {
    instruction
        .create_response()
        .deserialize(frame)
        .map_err(|e| convert_hal(device, e))
}

#[doc(hidden)]
pub fn expand_instruction<I: Instruction>(
    instruction: I,
    expansion: &mut Expansion<'_>,
) -> Result<impl Decode<<I::Response as Response>::Output> + use<I>, Error> {
    expansion.push_instruction(&instruction)?;
    Ok(move |device, frames| {
        let [frame] = exactly(frames)?;
        decode(device, &instruction, frame)
    })
}

#[doc(hidden)]
#[macro_export]
macro_rules! instruction_request {
    (@impl $ty:ty, $output:ty, |$replies:ident| $gather:expr) => {
        impl $crate::commands::Request for $ty {
            type Output = $output;
            type Reply = <<$ty as $crate::instruction::Instruction>::Response as $crate::instruction::Response>::Output;

            fn expand(
                self,
                expansion: &mut $crate::commands::Expansion<'_>,
            ) -> ::core::result::Result<
                impl $crate::commands::Decode<Self::Reply> + use<>,
                $crate::Error,
            > {
                $crate::commands::expand_instruction(self, expansion)
            }

            fn gather(
                $replies: $crate::commands::Replies<Self::Reply>,
            ) -> ::core::result::Result<Self::Output, $crate::Error> {
                Ok($gather)
            }
        }

        impl $crate::commands::ToOne for $ty {}
    };
    (read: $($ty:ty),+ $(,)?) => {$(
        $crate::instruction_request!(@impl $ty, $crate::commands::Replies<Self::Reply>, |replies| replies);
        impl $crate::commands::ToAll for $ty {}
    )+};
    (ack: $($ty:ty),+ $(,)?) => {$(
        $crate::instruction_request!(@impl $ty, (), |_replies| ());
        impl $crate::commands::ToAll for $ty {}
    )+};
    (ack_one: $($ty:ty),+ $(,)?) => {$(
        $crate::instruction_request!(@impl $ty, (), |_replies| ());
    )+};
}

#[doc(hidden)]
pub type Replies<R> = Vec<R>;
