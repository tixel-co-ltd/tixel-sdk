/// One entry per `Intensity` value, so the table covers the whole 8 bit intensity range.
pub const PWE_TABLE_SIZE: usize = 256;

/// The widest pulse an entry may hold, in slots.
///
/// Half of the 256 slot wave period, which is full scale for the half bridge output
/// (`specs/data-model.md`). Wider entries carry no meaning and would wrap the u8 edge
/// arithmetic of the face renderer, so both the client and the Array Module reject them.
pub const MAX_PULSE_WIDTH: u8 = 128;
