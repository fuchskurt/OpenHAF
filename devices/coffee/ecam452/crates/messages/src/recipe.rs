//! Recipes and their four bytes, which the messages and the EEPROM have.

use crate::drink::{Drink, Extra, Page};
use core::ops::RangeInclusive;
use ecam_model::{
    command::Recipe as Program,
    units::{Milligrams, Millilitres},
};

/// Most coffee of a brewing in ml.
pub const MOST_COFFEE: u8 = 250;
/// Coffee of a brewing in ml.
pub const COFFEE: RangeInclusive<u8> = 20..=MOST_COFFEE;
/// Milk in steps of 0.5 s, 3 to 75 s.
pub const MILK: RangeInclusive<u8> = 6..=150;
/// Water in steps of 5 ml, 20 to 500 ml.
pub const WATER: RangeInclusive<u8> = 4..=100;
/// Tenths of a second of a step of milk, and ml of a step of water.
pub const STEP: u16 = 5;

/// Bits of the first byte for the number of the drink.
const DRINK: u8 = 0x3F;

/// User of the machine, 0 to 3.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Profile(u8);

impl Profile {
    /// Number of the profiles.
    pub const COUNT: u8 = 4;

    /// Get the number, 0 to 3.
    #[inline]
    #[must_use = "the number is only read"]
    pub const fn get(self) -> u8 { self.0 }

    /// Get the profile with a valid `number`.
    #[cfg(test)]
    pub(crate) const fn known(number: u8) -> Self { Self(number) }

    /// Get the profile with a `number`, `None` if there is no such one.
    #[inline]
    #[must_use = "the profile is only made"]
    pub fn new(number: u8) -> Option<Self> { (number < Self::COUNT).then_some(Self(number)) }
}

/// Size of a drink.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum Size {
    /// Three quarters of a medium one.
    Small  = 0,
    /// Medium.
    #[default]
    Medium = 1,
    /// Four thirds of a medium one.
    Large  = 2,
}

impl Size {
    /// All sizes in the order of their codes.
    pub const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Large];

    /// Get the code.
    #[expect(clippy::as_conversions, reason = "the discriminant is the code")]
    const fn code(self) -> u8 { self as u8 }
}

/// Dose of each brewing.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum Strength {
    /// None: the coffee is already ground, or the drink has none.
    #[default]
    NoBeans    = 0,
    /// 7.5 g.
    VeryMild   = 1,
    /// 8.5 g.
    Mild       = 2,
    /// 9.5 g.
    Normal     = 3,
    /// 10.5 g.
    Strong     = 4,
    /// 11.4 g.
    VeryStrong = 5,
    /// 14 g, the only one of a double drink.
    Double     = 6,
}

impl Strength {
    /// All strengths in the order of their codes.
    pub const ALL: [Self; 7] =
        [Self::NoBeans, Self::VeryMild, Self::Mild, Self::Normal, Self::Strong, Self::VeryStrong, Self::Double];

    /// Get the strength whose dose fits best to `to` instead of `from` ml of
    /// coffee. Ground coffee and a double dose stay.
    #[inline]
    #[must_use = "the strength is only chosen"]
    pub fn balanced(self, from: u8, to: u8) -> Self {
        let weight = |own: Self| own.dose().map_or(0, |dose| u32::from(dose.get()));
        if matches!(self, Self::Double | Self::NoBeans) {
            return self;
        }
        let wish = weight(self).saturating_mul(to.into()).checked_div(from.into()).unwrap_or_else(|| weight(self));
        let steps = [Self::VeryMild, Self::Mild, Self::Normal, Self::Strong, Self::VeryStrong];
        steps.into_iter().min_by_key(|&own| weight(own).abs_diff(wish)).unwrap_or(self)
    }

    /// Get the code.
    #[expect(clippy::as_conversions, reason = "the discriminant is the code")]
    const fn code(self) -> u8 { self as u8 }

    /// Get the dose, `None` without beans.
    #[inline]
    #[must_use = "the dose is only read"]
    pub const fn dose(self) -> Option<Milligrams> {
        let dose = match self {
            Self::Double => 14_000,
            Self::Mild => 8_500,
            Self::NoBeans => return None,
            Self::Normal => 9_500,
            Self::Strong => 10_500,
            Self::VeryMild => 7_500,
            Self::VeryStrong => 11_400,
        };
        Some(Milligrams::new(dose))
    }

    /// Get the strength that the beans make of it. The first and the last one,
    /// and those with a fixed dose stay.
    #[inline]
    #[must_use = "the strength is only chosen"]
    pub const fn shifted(self, shift: Shift) -> Self {
        match (shift, self) {
            (Shift::Stronger, Self::VeryMild) | (Shift::Weaker, Self::Normal) => Self::Mild,
            (Shift::Stronger, Self::Mild) | (Shift::Weaker, Self::Strong) => Self::Normal,
            (Shift::Stronger, Self::Normal) | (Shift::Weaker, Self::VeryStrong) => Self::Strong,
            (Shift::Stronger, Self::Strong) => Self::VeryStrong,
            (Shift::Weaker, Self::Mild) => Self::VeryMild,
            _ => self,
        }
    }
}

/// What the beans change of the strength.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum Shift {
    /// Nothing.
    #[default]
    None     = 0,
    /// One step more.
    Stronger = 1,
    /// One step less.
    Weaker   = 2,
}

/// Kind of a tea, which gives the temperature of its water.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum Tea {
    /// 78 °C, and the value of all other drinks.
    #[default]
    Green   = 0,
    /// 86 °C.
    White   = 1,
    /// 91 °C.
    Oolong  = 2,
    /// 96 °C.
    Black   = 3,
    /// 96 °C.
    Fruit   = 4,
    /// 96 °C.
    Herbs   = 5,
    /// 96 °C.
    Rooibos = 6,
    /// 96 °C.
    Mint    = 7,
}

impl Tea {
    /// All kinds in the order of their codes.
    pub const ALL: [Self; 8] =
        [Self::Green, Self::White, Self::Oolong, Self::Black, Self::Fruit, Self::Herbs, Self::Rooibos, Self::Mint];

    /// Get the code.
    #[expect(clippy::as_conversions, reason = "the discriminant is the code")]
    const fn code(self) -> u8 { self as u8 }

    /// Get the temperature in °C.
    #[inline]
    #[must_use = "the temperature is only read"]
    pub const fn degrees(self) -> u8 {
        match self {
            Self::Black | Self::Fruit | Self::Herbs | Self::Mint | Self::Rooibos => 96,
            Self::Green => 78,
            Self::Oolong => 91,
            Self::White => 86,
        }
    }
}

/// What the user can choose of a drink.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Recipe {
    /// Coffee of each brewing in ml, 0 without coffee.
    pub coffee:   u8,
    /// Milk in steps of 0.5 s or water in steps of 5 ml, 0 without them.
    pub extra:    u8,
    /// Strength.
    pub strength: Strength,
    /// Kind of the tea.
    pub tea:      Tea,
}

impl Recipe {
    /// Whether all values are valid for `drink`.
    #[inline]
    #[must_use = "the recipe is only checked"]
    pub fn is_valid(&self, drink: Drink) -> bool {
        let has_coffee = if drink.has_coffee() { COFFEE.contains(&self.coffee) } else { self.coffee == 0 };
        let has_extra = match drink.extra() {
            Extra::Milk => MILK.contains(&self.extra),
            Extra::None => self.extra == 0,
            Extra::Water => WATER.contains(&self.extra),
        };
        has_coffee && has_extra && drink.takes(self.strength) && (drink.has_temperature() || self.tea == Tea::default())
    }
}

/// Which recipe is meant.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Key {
    /// Drink.
    pub drink:   Drink,
    /// User.
    pub profile: Profile,
    /// Size.
    pub size:    Size,
}

impl Key {
    /// Get the two bytes.
    #[inline]
    #[must_use = "the bytes are only made"]
    pub const fn bytes(self) -> [u8; 2] { [self.drink.number() | self.profile.get().wrapping_shl(6), self.size.code()] }

    /// Read the two `bytes`, `None` if one is invalid.
    #[inline]
    #[must_use = "the key is only read"]
    pub fn from_bytes(bytes: [u8; 2]) -> Option<Self> {
        let [first, size] = bytes;
        Some(Self {
            drink:   Drink::new(first & DRINK)?,
            profile: Profile::new(first.wrapping_shr(6))?,
            size:    *Size::ALL.get(usize::from(size))?,
        })
    }
}

/// Recipe with what it belongs to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Order {
    /// What it belongs to.
    pub key:    Key,
    /// Recipe.
    pub recipe: Recipe,
}

impl Order {
    /// Get the four bytes: the key with strength and temperature in the free
    /// bits of its second byte, coffee, and milk or water.
    #[inline]
    #[must_use = "the bytes are only made"]
    pub const fn bytes(&self) -> [u8; 4] {
        let [first, size] = self.key.bytes();
        let Recipe { coffee, extra, strength, tea } = self.recipe;
        [first, size | strength.code().wrapping_shl(2) | tea.code().wrapping_shl(5), coffee, extra]
    }

    /// Read the four `bytes`, `None` if one is invalid for the drink.
    #[inline]
    #[must_use = "the recipe is only read"]
    pub fn from_bytes(bytes: [u8; 4]) -> Option<Self> {
        let [first, second, coffee, extra] = bytes;
        let key = Key::from_bytes([first, second & 3])?;
        let strength = *Strength::ALL.get(usize::from(second.wrapping_shr(2) & 7))?;
        let tea = *Tea::ALL.get(usize::from(second.wrapping_shr(5)))?;
        let recipe = Recipe { coffee, extra, strength, tea };
        recipe.is_valid(key.drink).then_some(Self { key, recipe })
    }

    /// Get the recipe of the program, with the `shift` of the beans.
    #[inline]
    #[must_use = "the recipe is only made"]
    pub fn program(&self, shift: Shift) -> Program {
        let Key { drink, profile, size } = self.key;
        let Recipe { coffee, extra, strength, tea } = self.recipe;
        let adapted = strength.shifted(shift);
        let amount = u16::from(extra).saturating_mul(STEP);
        let (milk, water) = match drink.extra() {
            Extra::Milk => (amount, 0),
            Extra::None => (0, 0),
            Extra::Water => (0, amount),
        };
        Program {
            coffee: Millilitres::new(coffee.into()),
            coffee_first: drink.is_coffee_first(),
            cups: drink.cups(size),
            dose: adapted.dose(),
            is_double: drink.is_twice(),
            is_fixed: drink.is_cold_brew(),
            is_to_go: drink.page() == Page::ToGo,
            milk,
            // The program leaves the rinse out if it is not needed.
            pre_rinse: drink.has_coffee(),
            profile: profile.get().saturating_add(1),
            tea: tea.code(),
            water: Millilitres::new(water),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Key, Order, Profile, Recipe, Shift, Size, Strength, Tea};
    use crate::drink::Drink;
    use ecam_model::units::{Milligrams, Millilitres};

    /// Get the recipe of the firmware.
    fn order(drink: u8, profile: u8, size: Size) -> Order {
        let known = Drink::known(drink);
        Order { key: Key { drink: known, profile: Profile::known(profile), size }, recipe: known.given(size) }
    }

    #[test]
    fn each_recipe_goes_both_ways() {
        for drink in Drink::all() {
            for (profile, size) in (0..4).zip(Size::ALL.into_iter().cycle()) {
                let own = order(drink.number(), profile, size);
                assert_eq!(Order::from_bytes(own.bytes()), Some(own), "{own:?}");
                assert_eq!(Key::from_bytes(own.key.bytes()), Some(own.key), "{own:?}");
            }
        }
    }

    #[test]
    fn the_bits_have_their_places() {
        assert_eq!(order(8, 2, Size::Large).bytes(), [0x88, 0x12, 80, 55], "a cappuccino");
        assert_eq!(order(18, 0, Size::Medium).bytes(), [18, 0x61, 0, 30], "tea of 96 degrees");
    }

    #[test]
    fn invalid_bytes_are_refused() {
        for bytes in [
            [0, 0x0D, 40, 0],
            [51, 0x0D, 40, 0],
            [1, 0x0F, 40, 0],
            [1, 0x1D, 40, 0],
            [1, 0x19, 40, 0],
            [1, 0x2D, 40, 0],
            [1, 0x8D, 40, 0],
            [1, 0x0D, 19, 0],
            [1, 0x0D, 251, 0],
            [1, 0x0D, 40, 6],
            [8, 0x0D, 65, 5],
            [8, 0x0D, 65, 151],
            [17, 0x01, 0, 101],
            [17, 0x01, 20, 30],
        ] {
            assert_eq!(Order::from_bytes(bytes), None, "{bytes:?}");
        }
        assert_eq!(Key::from_bytes([1, 4]), None, "a strength is no size");
    }

    #[test]
    fn the_program_gets_all_values() {
        let latte = order(36, 1, Size::Medium).program(Shift::Stronger);
        assert_eq!((latte.milk, latte.coffee, latte.cups), (340, Millilitres::new(70), 1), "amounts");
        assert_eq!(latte.dose, Some(Milligrams::new(11_400)), "one step stronger");
        assert_eq!((latte.profile, latte.is_to_go, latte.is_fixed), (2, true, false), "traits");
        let pot = order(30, 0, Size::Large).program(Shift::None);
        assert_eq!((pot.cups, pot.is_fixed, pot.milk), (4, true, 0), "cold brew");
        let tea = order(18, 0, Size::Small).program(Shift::None);
        assert_eq!((tea.water, tea.dose, tea.pre_rinse, tea.tea), (Millilitres::new(115), None, false, 3), "tea");
    }

    #[test]
    fn the_beans_shift_by_one_step() {
        for (strength, weaker, stronger) in [
            (Strength::NoBeans, Strength::NoBeans, Strength::NoBeans),
            (Strength::VeryMild, Strength::VeryMild, Strength::Mild),
            (Strength::Normal, Strength::Mild, Strength::Strong),
            (Strength::VeryStrong, Strength::Strong, Strength::VeryStrong),
            (Strength::Double, Strength::Double, Strength::Double),
        ] {
            assert_eq!(strength.shifted(Shift::Weaker), weaker, "{strength:?}");
            assert_eq!(strength.shifted(Shift::Stronger), stronger, "{strength:?}");
            assert_eq!(strength.shifted(Shift::None), strength, "{strength:?}");
        }
        assert_eq!(Tea::ALL.map(Tea::degrees), [78, 86, 91, 96, 96, 96, 96, 96], "temperatures");
        assert_eq!(Recipe::default().coffee, 0, "nothing");
    }

    #[test]
    fn more_coffee_needs_more_beans() {
        for (from, to, strength) in [
            (40, 40, Strength::Normal),
            (40, 45, Strength::Strong),
            (40, 80, Strength::VeryStrong),
            (40, 35, Strength::Mild),
            (40, 20, Strength::VeryMild),
            (0, 20, Strength::Normal),
        ] {
            assert_eq!(Strength::Normal.balanced(from, to), strength, "{to} instead of {from} ml");
        }
        for own in [Strength::NoBeans, Strength::Double] {
            assert_eq!(own.balanced(40, 80), own, "a fixed dose");
        }
    }
}
