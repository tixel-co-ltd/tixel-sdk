use zerocopy::{Immutable, IntoBytes, KnownLayout, TryFromBytes, Unaligned};

macro_rules! bank_enum {
    ($name:ident) => {
        #[cfg_attr(feature = "defmt", derive(defmt::Format))]
        #[derive(
            Clone,
            Copy,
            Debug,
            Default,
            PartialEq,
            Eq,
            Hash,
            TryFromBytes,
            IntoBytes,
            KnownLayout,
            Immutable,
            Unaligned,
        )]
        #[repr(u8)]
        pub enum $name {
            #[default]
            B0 = 0,
            B1 = 1,
        }

        impl $name {
            #[must_use]
            pub const fn as_u8(self) -> u8 {
                self as u8
            }
        }
    };
}

bank_enum!(PatternBank);
bank_enum!(ModulationBank);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_two_banks_parse() {
        assert_eq!(
            PatternBank::try_read_from_bytes(&[0]).ok(),
            Some(PatternBank::B0)
        );
        assert_eq!(
            ModulationBank::try_read_from_bytes(&[1]).ok(),
            Some(ModulationBank::B1)
        );
        assert!(PatternBank::try_read_from_bytes(&[2]).is_err());
        assert!(ModulationBank::try_read_from_bytes(&[0xFF]).is_err());
    }
}
