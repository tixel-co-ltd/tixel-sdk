mod constant;
mod error;
mod fourier;
mod quantize;
mod radiation_pressure;
mod sampling;
mod sine;
mod square;

pub use constant::constant;
pub use error::ModulationError;
pub use fourier::{FourierOption, SineComponent, fourier};
pub use radiation_pressure::radiation_pressure;
pub use sampling::samples_per_period;
pub use sine::{SineOption, sine};
pub use square::{SquareOption, square};

use tixel_firmware_protocol::array::MOD_BUF_SIZE;

#[must_use]
pub fn modulation_buffer() -> Vec<u8> {
    Vec::with_capacity(MOD_BUF_SIZE)
}
