#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Bank {
    #[default]
    B0 = 0,
    B1 = 1,
}
