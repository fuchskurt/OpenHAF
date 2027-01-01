//! Drinks with their numbers, names and amounts.
#![expect(clippy::non_ascii_literal, reason = "the display shows German names")]

use crate::recipe::{MOST_COFFEE, Recipe, Shift, Size, Strength, Tea};
use core::ops::RangeInclusive;
use ecam_model::observation::Accessory;

/// Code of the tea in the program.
const TEA: u8 = 0x2B;
/// Codes of the drinks with cold water in the program.
const COLD_BREWS: RangeInclusive<u8> = 0x32..=0x36;
/// Steps to which an amount of coffee in ml is rounded.
const STEP: u16 = 5;
/// Most coffee in ml with milk or water. From 81 ml on the boiler is less hot.
const MOST_MIXED: u16 = 80;
/// Most hot coffee in ml of a usual dose.
const MOST_HOT: u16 = 200;
/// Most coffee in ml of a usual dose that is brewed cold, drunk with ice or
/// taken along.
const MOST_ICED: u16 = 180;
/// Most water in steps of 5 ml. With its coffee it fits into a travel mug.
const MOST_WATER: u16 = 64;

/// Trait: the coffee comes before the milk.
const COFFEE_FIRST: u8 = 0x01;
/// Trait: it counts as two.
const TWICE: u8 = 0x02;
/// Trait: it always has the largest dose.
const LARGE: u8 = 0x04;
/// Trait: its milk needs the container for cold foam.
const COLD: u8 = 0x08;
/// Trait: the size is the number of brewings.
const POT: u8 = 0x10;

/// Content without anything beside coffee.
const PURE: (Extra, u8) = (Extra::None, 0);

/// Names of all drinks in the order of their numbers from 1 on.
const NAMES: [&str; 50] = [
    "Espresso",
    "2x Espresso",
    "Kaffee",
    "Langer Kaffee",
    "Doppio+",
    "Americano",
    "Kaffeekanne",
    "Cappuccino",
    "Latte Macchiato",
    "Milchkaffee",
    "Flat White",
    "Espresso Macchiato",
    "Cappuccino Doppio+",
    "Cappuccino Mix",
    "Cortado",
    "Heiße Milch",
    "Heißwasser",
    "Tee",
    "Kaffee auf Eis",
    "Espresso auf Eis",
    "Eis-Americano",
    "Eis-Cappuccino",
    "Eis-Cappuccino Mix",
    "Eis-Latte Macchiato",
    "Eis-Milchkaffee",
    "Eis-Flat White",
    "Kalte Milch",
    "Cold Brew",
    "Cold Brew Espresso",
    "Cold Brew Kanne",
    "Cold Brew Latte",
    "Cold Brew Cappuccino",
    "Americano",
    "Cappuccino",
    "Cappuccino Mix",
    "Latte Macchiato",
    "Milchkaffee",
    "Flat White",
    "Heiße Milch",
    "Kaffee auf Eis",
    "Eis-Americano",
    "Eis-Cappuccino",
    "Eis-Cappuccino Mix",
    "Eis-Latte Macchiato",
    "Eis-Milchkaffee",
    "Eis-Flat White",
    "Kalte Milch",
    "Cold Brew",
    "Cold Brew Latte",
    "Cold Brew Cappuccino",
];

/// Contents of all drinks in the same order.
const ROWS: [Row; 50] = [
    Row::coffee(0x03, (40, Strength::Strong), PURE, 0),
    Row::coffee(0x0A, (80, Strength::Double), PURE, TWICE | LARGE),
    Row::coffee(0x05, (180, Strength::VeryStrong), PURE, 0),
    Row::coffee(0x06, (160, Strength::VeryStrong), PURE, 0),
    Row::coffee(0x07, (120, Strength::Double), PURE, LARGE),
    Row::coffee(0x29, (40, Strength::Strong), water(110), 0),
    Row::coffee(0x2C, (125, Strength::Normal), PURE, POT),
    Row::coffee(0x0E, (65, Strength::Normal), milk(207), 0),
    Row::coffee(0x0F, (60, Strength::Normal), milk(318), 0),
    Row::coffee(0x10, (60, Strength::Strong), milk(435), 0),
    Row::coffee(0x11, (60, Strength::VeryStrong), milk(280), COFFEE_FIRST),
    Row::coffee(0x12, (30, Strength::Normal), milk(59), 0),
    Row::coffee(0x14, (100, Strength::Double), milk(184), LARGE),
    Row::coffee(0x15, (65, Strength::Normal), milk(207), COFFEE_FIRST),
    Row::coffee(0x16, (40, Strength::Normal), milk(70), COFFEE_FIRST),
    Row::plain(0x13, milk(442), 0),
    Row::plain(0x25, water(150), 0),
    Row::plain(TEA, water(150), 0),
    Row::coffee(0x2E, (100, Strength::VeryStrong), PURE, 0),
    Row::coffee(0x20, (40, Strength::Strong), PURE, 0),
    Row::coffee(0x19, (40, Strength::Strong), water(90), 0),
    Row::coffee(0x1A, (65, Strength::Strong), milk(94), COLD),
    Row::coffee(0x1C, (65, Strength::Strong), milk(97), COLD | COFFEE_FIRST),
    Row::coffee(0x1B, (65, Strength::Strong), milk(143), COLD),
    Row::coffee(0x1F, (65, Strength::Strong), milk(171), COLD | COFFEE_FIRST),
    Row::coffee(0x1D, (60, Strength::Strong), milk(104), COLD | COFFEE_FIRST),
    Row::plain(0x1E, milk(187), COLD),
    Row::coffee(0x32, (120, Strength::VeryStrong), PURE, 0),
    Row::coffee(0x34, (60, Strength::VeryStrong), PURE, 0),
    Row::coffee(0x33, (120, Strength::VeryStrong), PURE, POT),
    Row::coffee(0x35, (60, Strength::VeryStrong), milk(159), COLD),
    Row::coffee(0x36, (60, Strength::VeryStrong), milk(88), COLD | COFFEE_FIRST),
    Row::coffee(0x29, (70, Strength::VeryStrong), water(285), 0),
    Row::coffee(0x0E, (70, Strength::VeryStrong), milk(309), 0),
    Row::coffee(0x15, (70, Strength::VeryStrong), milk(277), COFFEE_FIRST),
    Row::coffee(0x0F, (70, Strength::Strong), milk(342), 0),
    Row::coffee(0x10, (70, Strength::Strong), milk(468), 0),
    Row::coffee(0x11, (70, Strength::VeryStrong), milk(390), COFFEE_FIRST),
    Row::plain(0x13, milk(447), 0),
    Row::coffee(0x2E, (150, Strength::VeryStrong), PURE, 0),
    Row::coffee(0x19, (55, Strength::VeryStrong), water(110), 0),
    Row::coffee(0x1A, (65, Strength::Strong), milk(97), COLD),
    Row::coffee(0x1C, (65, Strength::Strong), milk(97), COLD | COFFEE_FIRST),
    Row::coffee(0x1B, (65, Strength::Strong), milk(143), COLD),
    Row::coffee(0x1F, (65, Strength::Strong), milk(171), COLD | COFFEE_FIRST),
    Row::coffee(0x1D, (60, Strength::Strong), milk(104), COLD | COFFEE_FIRST),
    Row::plain(0x1E, milk(187), COLD),
    Row::coffee(0x32, (150, Strength::VeryStrong), PURE, 0),
    Row::coffee(0x35, (60, Strength::VeryStrong), milk(159), COLD),
    Row::coffee(0x36, (60, Strength::VeryStrong), milk(96), COLD | COFFEE_FIRST),
];

/// What a drink has beside coffee.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Extra {
    /// Milk, in steps of 0.5 s.
    Milk,
    /// Nothing.
    None,
    /// Water, in steps of 5 ml.
    Water,
}

/// Page of the display with the drink, one for each of three touch keys.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    /// Iced, and brewed with cold water.
    Cold,
    /// Hot.
    Hot,
    /// For a travel mug.
    ToGo,
}

/// What a drink is made of in its medium size.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Row {
    /// Code in the program.
    code:     u8,
    /// Coffee of each brewing in ml.
    coffee:   u8,
    /// Milk or water in steps.
    extra:    (Extra, u8),
    /// Strength.
    strength: Strength,
    /// Traits.
    traits:   u8,
}

impl Row {
    /// Create a drink with coffee in ml and its strength.
    const fn coffee(code: u8, brewing: (u8, Strength), extra: (Extra, u8), traits: u8) -> Self {
        let (coffee, strength) = brewing;
        Self { code, coffee, extra, strength, traits }
    }

    /// Create a drink without coffee.
    const fn plain(code: u8, extra: (Extra, u8), traits: u8) -> Self {
        Self { code, coffee: 0, extra, strength: Strength::NoBeans, traits }
    }
}

/// Number of a drink, 1 to 50.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub struct Drink(u8);

impl Drink {
    /// Number of the drinks.
    pub const COUNT: u8 = 50;
    /// Last drink of the page for hot ones, and the last one of that for cold
    /// ones.
    const ENDS: [u8; 2] = [18, 32];

    /// Get all drinks in their order.
    #[inline]
    pub fn all() -> impl Iterator<Item = Self> { (1..=Self::COUNT).map(Self) }

    /// Get the code in the program.
    #[inline]
    #[must_use = "the code is only read"]
    pub fn code(self) -> u8 { self.row().code }

    /// Get the brewings of a size.
    #[inline]
    #[must_use = "the number is only read"]
    pub fn cups(self, size: Size) -> u8 {
        let row = self.row();
        match (row.coffee, row.traits & POT, size) {
            (0, ..) => 0,
            (_, 0, _) => 1,
            (_, _, Size::Small) => 2,
            (_, _, Size::Medium) => 3,
            (_, _, Size::Large) => 4,
        }
    }

    /// Get what it has beside coffee.
    #[inline]
    #[must_use = "the content is only read"]
    pub fn extra(self) -> Extra { self.row().extra.0 }

    /// Whether `accessory` can give what it needs. Water of a coffee comes
    /// through the brew unit.
    #[inline]
    #[must_use = "the accessory is only compared"]
    pub fn fits(self, accessory: Accessory) -> bool { self.needs().is_none_or(|needed| needed == accessory) }

    /// Get the recipe of the firmware for a size.
    #[inline]
    #[must_use = "the recipe is only made"]
    pub fn given(self, size: Size) -> Recipe {
        let row = self.row();
        let (content, extra) = row.extra;
        let most_extra = if content == Extra::Water { MOST_WATER } else { u16::MAX };
        let (coffee, steps) = match (row.traits & POT, size) {
            (0, Size::Large | Size::Small) => (
                scaled(row.coffee.into(), size, STEP).min(self.most()).saturating_cast(),
                scaled(extra.into(), size, 1).min(most_extra).saturating_cast(),
            ),
            _ => (row.coffee, extra),
        };
        // More water needs more coffee, but a pot has more brewings.
        let strength = match (row.traits & POT, size) {
            (0, Size::Large) => row.strength.shifted(Shift::Stronger),
            _ => row.strength,
        };
        let tea = if self.has_temperature() { Tea::Black } else { Tea::default() };
        Recipe { coffee, extra: steps, strength, tea }
    }

    /// Whether it has coffee.
    #[inline]
    #[must_use = "the content is only read"]
    pub fn has_coffee(self) -> bool { self.row().coffee > 0 }

    /// Whether its water has a temperature to choose.
    #[inline]
    #[must_use = "the content is only read"]
    pub fn has_temperature(self) -> bool { self.code() == TEA }

    /// Whether the coffee comes before the milk.
    #[inline]
    #[must_use = "the order is only read"]
    pub fn is_coffee_first(self) -> bool { self.row().traits & COFFEE_FIRST != 0 }

    /// Whether it is brewed with cold water.
    #[inline]
    #[must_use = "the way is only read"]
    pub fn is_cold_brew(self) -> bool { COLD_BREWS.contains(&self.code()) }

    /// Whether it counts as two.
    pub(crate) fn is_twice(self) -> bool { self.row().traits & TWICE != 0 }

    /// Get the drink with a valid `number`.
    #[cfg(test)]
    pub(crate) const fn known(number: u8) -> Self { Self(number) }

    /// Get the most coffee in ml that a size makes of it.
    fn most(self) -> u16 {
        let row = self.row();
        match (row.extra.0, self.page()) {
            _ if row.traits & LARGE != 0 => MOST_COFFEE.into(),
            (Extra::Milk | Extra::Water, _) => MOST_MIXED,
            (Extra::None, Page::Hot) => MOST_HOT,
            (Extra::None, Page::Cold | Page::ToGo) => MOST_ICED,
        }
    }

    /// Get the name on the display. Drinks to go have that of the same drink on
    /// another page.
    #[inline]
    #[must_use = "the name is only read"]
    pub fn name(self) -> &'static str { NAMES.get(usize::from(self.0.saturating_sub(1))).copied().unwrap_or_default() }

    /// Get the accessory that it needs, `None` if any one will do.
    #[inline]
    #[must_use = "the accessory is only read"]
    pub fn needs(self) -> Option<Accessory> {
        let row = self.row();
        match (row.extra.0, row.coffee, row.traits & COLD) {
            (Extra::Milk, _, 0) => Some(Accessory::HotMilk),
            (Extra::Milk, ..) => Some(Accessory::ColdMilk),
            (Extra::Water, 0, _) => Some(Accessory::Spout),
            (Extra::None | Extra::Water, ..) => None,
        }
    }

    /// Get the drink with a `number`, `None` if there is no such one.
    #[inline]
    #[must_use = "the drink is only made"]
    pub fn new(number: u8) -> Option<Self> { (1..=Self::COUNT).contains(&number).then_some(Self(number)) }

    /// Get the number.
    #[inline]
    #[must_use = "the number is only read"]
    pub const fn number(self) -> u8 { self.0 }

    /// Get its page of the display.
    #[inline]
    #[must_use = "the page is only read"]
    pub const fn page(self) -> Page {
        let [hot, cold] = Self::ENDS;
        if self.0 <= hot {
            Page::Hot
        } else if self.0 <= cold {
            Page::Cold
        } else {
            Page::ToGo
        }
    }

    /// Get its row.
    fn row(self) -> Row {
        // Each number has a row.
        ROWS.get(usize::from(self.0.saturating_sub(1))).copied().unwrap_or(Row::plain(0, PURE, 0))
    }

    /// Whether it may have this `strength`.
    #[inline]
    #[must_use = "the strength is only compared"]
    pub fn takes(self, strength: Strength) -> bool {
        let row = self.row();
        match strength {
            Strength::Double => row.traits & LARGE != 0,
            Strength::NoBeans => row.coffee == 0 || row.traits & (LARGE | POT) == 0 && !self.is_cold_brew(),
            Strength::Mild | Strength::Normal | Strength::Strong | Strength::VeryMild | Strength::VeryStrong => {
                row.coffee > 0 && row.traits & LARGE == 0
            },
        }
    }
}

/// Get milk of `tenths` of a second in steps of 0.5 s.
const fn milk(tenths: u16) -> (Extra, u8) {
    // nonzero: a constant.
    (Extra::Milk, tenths.saturating_add(2).wrapping_div(5).saturating_cast())
}

/// Get an `amount` for a size, rounded to a multiple of `step`: a small one has
/// three quarters, and a large one four thirds.
fn scaled(amount: u16, size: Size, step: u16) -> u16 {
    let (most, least) = match size {
        Size::Large => (4, 3),
        Size::Medium => (1, 1),
        Size::Small => (3, 4),
    };
    let parts = u16::saturating_mul(least, step);
    let half = parts.wrapping_shr(1);
    amount.saturating_mul(most).saturating_add(half).checked_div(parts).unwrap_or(0).saturating_mul(step)
}

/// Get `volume` ml of water in steps of 5 ml.
const fn water(volume: u16) -> (Extra, u8) {
    // nonzero: a constant.
    (Extra::Water, volume.wrapping_div(5).saturating_cast())
}

#[cfg(test)]
mod tests {
    use super::{Drink, Extra, Page};
    use crate::recipe::{Size, Strength};
    use alloc::vec::Vec;
    use ecam_model::{observation::Accessory, settings::Grindings, units::Milligrams};

    /// Get the drink with this number.
    const fn drink(number: u8) -> Drink { Drink::known(number) }

    #[test]
    fn each_drink_has_a_valid_recipe_in_each_size() {
        for one in Drink::all() {
            let recipes = Size::ALL.map(|size| one.given(size));
            assert!(recipes.iter().all(|recipe| recipe.is_valid(one)), "{one:?}: {recipes:?}");
            let [small, medium, large] = Size::ALL.map(|size| {
                let recipe = one.given(size);
                let coffee = u16::from(recipe.coffee).strict_mul(one.cups(size).into());
                coffee.strict_add(recipe.extra.into())
            });
            assert!(small < medium && medium < large, "{one:?} grows: {small}, {medium}, {large}");
            assert_eq!(one.extra() == Extra::None, recipes.iter().all(|recipe| recipe.extra == 0), "{one:?}");
        }
    }

    #[test]
    fn names_differ_on_a_page() {
        for page in [Page::Hot, Page::Cold, Page::ToGo] {
            let mut names: Vec<_> = Drink::all().filter(|one| one.page() == page).map(Drink::name).collect();
            let count = names.len();
            names.sort_unstable();
            names.dedup();
            assert_eq!(names.len(), count, "{page:?}");
            assert!(names.iter().all(|name| (1..=20).contains(&name.chars().count())), "{names:?}");
        }
        assert_eq!([18, 19, 32, 33].map(|number| drink(number).page()), [
            Page::Hot,
            Page::Cold,
            Page::Cold,
            Page::ToGo
        ]);
        assert_eq!((Drink::new(0), Drink::new(51)), (None, None), "no drinks");
    }

    #[test]
    fn the_sizes_have_their_share() {
        for (number, expected) in
            [(1, [(30, 0), (40, 0), (55, 0)]), (8, [(50, 31), (65, 41), (80, 55)]), (17, [(0, 23), (0, 30), (0, 40)])]
        {
            let found = Size::ALL.map(|size| {
                let recipe = drink(number).given(size);
                (recipe.coffee, recipe.extra)
            });
            assert_eq!(found, expected, "{number}");
        }
        assert_eq!(Size::ALL.map(|size| (drink(7).given(size).coffee, drink(7).cups(size))), [
            (125, 2),
            (125, 3),
            (125, 4)
        ]);
    }

    #[test]
    fn a_large_drink_has_more_coffee() {
        for (number, expected) in [
            (1, [Strength::Strong, Strength::Strong, Strength::VeryStrong]),
            (2, [Strength::Double; 3]),
            (3, [Strength::VeryStrong; 3]),
            (7, [Strength::Normal; 3]),
            (8, [Strength::Normal, Strength::Normal, Strength::Strong]),
            (16, [Strength::NoBeans; 3]),
        ] {
            assert_eq!(Size::ALL.map(|size| drink(number).given(size).strength), expected, "{number}");
        }
    }

    #[test]
    fn a_large_drink_has_a_limit() {
        for (number, expected) in [
            (3, (200, 0)),
            (4, (200, 0)),
            (5, (160, 0)),
            (13, (135, 49)),
            (33, (80, 64)),
            (40, (180, 0)),
            (41, (75, 29)),
        ] {
            let recipe = drink(number).given(Size::Large);
            assert_eq!((recipe.coffee, recipe.extra), expected, "{number}");
        }
    }

    #[test]
    fn a_coffee_is_not_thin() {
        let single =
            Grindings::MOST_SINGLE.strict_mul(Milligrams::EDGE.get().into()).strict_div(256).strict_cast::<u16>();
        // Most ml for each gram that is ground.
        for (size, most) in [(Size::Small, 18), (Size::Medium, 18), (Size::Large, 20)] {
            for one in Drink::all() {
                let recipe = one.given(size);
                let Some(dose) = recipe.strength.dose() else { continue };
                let ground = if recipe.strength == Strength::Double { dose.get() } else { dose.get().min(single) };
                let is_enough = u32::from(recipe.coffee).strict_mul(1_000) <= u32::from(ground).strict_mul(most);
                assert!(is_enough, "{one:?}: {recipe:?}");
            }
        }
    }

    #[test]
    fn a_drink_to_go_is_not_smaller() {
        for one in Drink::all().filter(|other| other.page() == Page::ToGo) {
            for same in Drink::all().filter(|other| other.code() == one.code() && other.page() != Page::ToGo) {
                for size in Size::ALL {
                    let (mug, cup) = (one.given(size), same.given(size));
                    assert!(mug.coffee >= cup.coffee && mug.extra >= cup.extra, "{one:?}: {mug:?}, {cup:?}");
                }
            }
        }
    }

    #[test]
    fn each_drink_has_its_accessory() {
        for (number, needed) in [
            (1, None),
            (6, None),
            (8, Some(Accessory::HotMilk)),
            (17, Some(Accessory::Spout)),
            (22, Some(Accessory::ColdMilk)),
            (31, Some(Accessory::ColdMilk)),
            (34, Some(Accessory::HotMilk)),
        ] {
            assert_eq!(drink(number).needs(), needed, "{number}");
        }
        assert!(!drink(8).fits(Accessory::ColdMilk) && drink(1).fits(Accessory::Unknown), "what fits");
    }

    #[test]
    fn only_some_drinks_take_ground_coffee() {
        for (number, ground, usual, double) in
            [(1, true, true, false), (2, false, false, true), (7, false, true, false), (17, true, false, false)]
        {
            let found = [Strength::NoBeans, Strength::Strong, Strength::Double].map(|one| drink(number).takes(one));
            assert_eq!(found, [ground, usual, double], "{number}");
        }
        assert!(!drink(28).takes(Strength::NoBeans), "cold brew");
    }
}
