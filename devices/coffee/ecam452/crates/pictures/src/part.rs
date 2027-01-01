//! Numbers of the parts.

use crate::names::{DRINKS, FILMS, FONTS, KEYS, SIGNS, SYMBOLS, TABLES};

/// Bits of a number without the family.
const PLACE: u16 = 0x0FFF;

/// Kind of a part, the highest four bits of its number.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Family {
    /// Program of the surface.
    Program = 0,
    /// Drinks.
    Drink   = 1,
    /// Parts of the films.
    Film    = 2,
    /// Fonts.
    Font    = 3,
    /// Keys and controls.
    Key     = 4,
    /// Small symbols.
    Sign    = 5,
    /// Discs with a symbol.
    Symbol  = 6,
    /// Tables of the films.
    Table   = 7,
}

impl Family {
    /// Get the highest bits.
    #[expect(clippy::as_conversions, reason = "the discriminant is the number of the family")]
    const fn bits(self) -> u16 { u16::from_le_bytes([0, self as u8]).wrapping_shl(4) }

    /// Get the names of its parts. The program is the only one of its family.
    const fn names(self) -> &'static [&'static str] {
        match self {
            Self::Drink => &DRINKS,
            Self::Film => &FILMS,
            Self::Font => &FONTS,
            Self::Key => &KEYS,
            Self::Program => &["surface"],
            Self::Sign => &SIGNS,
            Self::Symbol => &SYMBOLS,
            Self::Table => &TABLES,
        }
    }
}

/// Size of the picture of a drink in points.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Size {
    /// 200 x 260.
    Large,
    /// 162 x 211.
    Middle,
    /// 124 x 161.
    Small,
    /// 120 x 110, for six on a page.
    Tile,
}

/// Number of a part.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Part(u16);

impl Part {
    /// Program of the surface.
    pub const PROGRAM: Self = Self(Family::Program.bits());

    /// Get the picture of the drink with this `name`.
    #[inline]
    #[must_use = "the part is only sought"]
    pub const fn drink(name: &str, size: Size) -> Option<Self> {
        let offset = match size {
            Size::Large => 0,
            Size::Middle => 1,
            Size::Small => 2,
            Size::Tile => 3,
        };
        match Self::named(Family::Drink, name) {
            Some(Self(number)) => Some(Self(number.saturating_add(offset))),
            None => None,
        }
    }

    /// Get the number.
    #[inline]
    #[must_use = "the number is only read"]
    pub const fn get(self) -> u16 { self.0 }

    /// Get the part with this `name`, a drink in its large size. In a constant
    /// a wrong name does not build, and no name reaches the firmware.
    #[inline]
    #[must_use = "the part is only sought"]
    pub const fn named(family: Family, name: &str) -> Option<Self> {
        let share = if matches!(family, Family::Drink) { 4 } else { 1 };
        let mut number = family.bits();
        let mut rest = family.names();
        while let Some((first, others)) = rest.split_first() {
            if is_same(first.as_bytes(), name.as_bytes()) {
                return Some(Self(number));
            }
            number = number.saturating_add(share);
            rest = others;
        }
        None
    }

    /// Create from a `number`.
    #[inline]
    #[must_use = "the part is only made"]
    pub const fn new(number: u16) -> Self { Self(number) }
}

const _: () = {
    assert!(DRINKS.len().strict_mul(4) <= 0x1000, "the drinks have room");
    assert!(FILMS.len() <= 0x1000, "the films have room");
    assert!(Family::Drink.bits() & PLACE == 0, "a family has the bits above");
};

/// Whether two names are the same, also in constants.
const fn is_same(mut one: &[u8], mut other: &[u8]) -> bool {
    while let (Some((first, rest)), Some((second, others))) = (one.split_first(), other.split_first()) {
        if *first != *second {
            return false;
        }
        one = rest;
        other = others;
    }
    one.is_empty() && other.is_empty()
}

#[cfg(test)]
mod tests {
    use super::{Family, Part, Size};
    use alloc::collections::BTreeSet;

    #[test]
    fn each_name_has_its_own_number() {
        let mut numbers = BTreeSet::new();
        for family in [
            Family::Drink,
            Family::Film,
            Family::Font,
            Family::Key,
            Family::Program,
            Family::Sign,
            Family::Symbol,
            Family::Table,
        ] {
            for name in family.names() {
                let part = Part::named(family, name);
                assert!(part.is_some_and(|own| numbers.insert(own.get())), "{name} is there twice");
            }
        }
        assert_eq!(Part::named(Family::Drink, "cappucino"), None, "a wrong name");
        assert_eq!(Part::named(Family::Program, "surface"), Some(Part::PROGRAM), "the program");
    }

    #[test]
    fn a_drink_has_four_sizes() {
        let sizes = [Size::Large, Size::Middle, Size::Small, Size::Tile];
        let numbers = sizes.map(|size| Part::drink("espresso2", size).map(Part::get));
        assert_eq!(numbers, [0x1004, 0x1005, 0x1006, 0x1007].map(Some), "the second drink");
    }
}
