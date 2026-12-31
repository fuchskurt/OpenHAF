//! Counters of the beverages.

use crate::{
    beverage::Beverage,
    ledger::{Ledger, parameter},
};
use core::ops::{BitOr, RangeInclusive};
use ecam_model::{record::Parameter, units::Millilitres};

/// Fewest pulses of a coffee or of hot water that counts.
const FEWEST_WATER: u32 = 36;
/// Fewest pulses of steam that count.
const FEWEST_STEAM: u32 = 26;
/// Bit of the profile for learned amounts.
const LEARNED: u8 = 0x80;

/// Trait of a code and content of a recipe: coffee.
const COFFEE: u8 = 0x01;
/// Trait of a code and content of a recipe: milk or steam.
const MILK: u8 = 0x02;
/// Trait of a code and content of a recipe: hot water.
const WATER: u8 = 0x04;
/// Trait of a code: always one cup.
const SINGLE: u8 = 0x10;
/// Trait of a code: always two cups.
const DOUBLE: u8 = 0x20;

/// What counts for each code from 2 on.
const CODES: [Row; 53] = [
    Row { counter: 26, kind: Some(Kind::Plain), traits: COFFEE },
    Row { counter: 9, kind: Some(Kind::Black), traits: COFFEE },
    Row { counter: 27, kind: Some(Kind::Plain), traits: COFFEE },
    Row { counter: 10, kind: Some(Kind::Plain), traits: COFFEE },
    Row { counter: 11, kind: Some(Kind::Plain), traits: COFFEE },
    Row { counter: 12, kind: Some(Kind::Plain), traits: COFFEE },
    Row::NONE,
    Row { counter: 26, kind: Some(Kind::Plain), traits: COFFEE | DOUBLE },
    Row { counter: 9, kind: Some(Kind::Black), traits: COFFEE | DOUBLE },
    Row { counter: 27, kind: Some(Kind::Plain), traits: COFFEE | DOUBLE },
    Row::NONE,
    Row::NONE,
    Row { counter: 14, kind: Some(Kind::Milky), traits: COFFEE | MILK },
    Row { counter: 15, kind: Some(Kind::Milky), traits: COFFEE | MILK },
    Row { counter: 16, kind: Some(Kind::Milky), traits: COFFEE | MILK },
    Row { counter: 17, kind: Some(Kind::Milky), traits: COFFEE | MILK },
    Row { counter: 18, kind: Some(Kind::Milky), traits: COFFEE | MILK },
    Row { counter: 19, kind: Some(Kind::Steam), traits: MILK },
    Row { counter: 20, kind: Some(Kind::Milky), traits: COFFEE | MILK },
    Row { counter: 22, kind: Some(Kind::Milky), traits: COFFEE | MILK },
    Row { counter: 31, kind: Some(Kind::Milky), traits: COFFEE | MILK },
    Row::NONE,
    Row::NONE,
    Row { counter: 80, kind: None, traits: 0 },
    Row { counter: 81, kind: None, traits: 0 },
    Row { counter: 82, kind: None, traits: 0 },
    Row { counter: 83, kind: None, traits: 0 },
    Row { counter: 84, kind: None, traits: 0 },
    Row { counter: 85, kind: None, traits: 0 },
    Row { counter: 86, kind: None, traits: 0 },
    Row { counter: 87, kind: None, traits: 0 },
    Row { counter: 88, kind: None, traits: 0 },
    Row { counter: 89, kind: None, traits: 0 },
    Row::NONE,
    Row::NONE,
    Row { counter: 23, kind: Some(Kind::Water), traits: WATER | SINGLE },
    Row { counter: 24, kind: Some(Kind::Water), traits: MILK | SINGLE },
    Row { counter: 25, kind: Some(Kind::Water), traits: MILK | SINGLE },
    Row { counter: 21, kind: Some(Kind::Water), traits: MILK | SINGLE },
    Row { counter: 13, kind: Some(Kind::Plain), traits: COFFEE | WATER },
    Row { counter: 28, kind: Some(Kind::Water), traits: COFFEE | MILK | SINGLE },
    Row { counter: 29, kind: Some(Kind::Water), traits: WATER | SINGLE },
    Row { counter: 30, kind: Some(Kind::Water), traits: COFFEE | SINGLE },
    Row { counter: 33, kind: None, traits: 0 },
    Row { counter: 34, kind: Some(Kind::Plain), traits: COFFEE },
    Row { counter: 32, kind: Some(Kind::Plain), traits: COFFEE | WATER },
    Row::NONE,
    Row::NONE,
    Row { counter: 72, kind: Some(Kind::Plain), traits: COFFEE | SINGLE },
    Row { counter: 74, kind: Some(Kind::Water), traits: COFFEE | SINGLE },
    Row { counter: 73, kind: Some(Kind::Plain), traits: COFFEE | SINGLE },
    Row { counter: 75, kind: Some(Kind::Milky), traits: COFFEE | MILK | SINGLE },
    Row { counter: 76, kind: Some(Kind::Milky), traits: COFFEE | MILK | SINGLE },
];
/// What counts for the codes in [`NAMED`].
const NAMED_ROW: Row = Row { counter: 0, kind: Some(Kind::Black), traits: COFFEE };
/// Codes with counters of their own from 2035 on.
const NAMED: RangeInclusive<u8> = 0x5B..=0x60;
/// Codes of the iced beverages.
const ICED: RangeInclusive<u8> = 0x19..=0x22;

/// Fact about a beverage: it has coffee.
const HAS_COFFEE: u16 = 0x0001;
/// Fact about a beverage: it is coffee without anything.
const IS_BLACK: u16 = 0x0002;
/// Fact about a beverage: it is coffee without milk.
const IS_DRINK: u16 = 0x0004;
/// Fact about a beverage: it is coffee with milk.
const IS_MILKY: u16 = 0x0008;
/// Fact about a beverage: it is iced.
const IS_ICED: u16 = 0x0020;
/// Fact about a beverage: it is brewed with cold water.
const IS_COLD: u16 = 0x1000;
/// Fact about a beverage: it is brewed with hot water.
const IS_WARM: u16 = 0x2000;
/// Fact about a beverage: the descaling is due.
const IS_OVERDUE: u16 = 0x4000;

/// Counters with what they count, and the facts that a beverage needs for them.
const COUNTERS: [(Parameter, Unit, u16); 9] = [
    (parameter::OVERDUE, Unit::Cups, IS_OVERDUE),
    (parameter::BREWINGS, Unit::Cups, HAS_COFFEE | IS_WARM),
    (parameter::COLD_BREWINGS, Unit::Cups, HAS_COFFEE | IS_COLD),
    (parameter::COLD_BREWS, Unit::Cups, IS_COLD),
    (Parameter::new(2_004), Unit::Cups, IS_BLACK),
    (Parameter::new(3_004), Unit::Drink, IS_DRINK),
    (Parameter::new(3_005), Unit::Coffee, IS_MILKY),
    (Parameter::new(3_006), Unit::Milk, IS_MILKY),
    (Parameter::new(4_000), Unit::Cups, HAS_COFFEE | IS_ICED),
];

/// Pulses of the flow meter for each kind of content.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Drawn {
    /// Coffee.
    pub coffee: u32,
    /// Steam.
    pub milk:   u32,
    /// Hot water.
    pub water:  u32,
}

/// What a counter counts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Unit {
    /// Pulses of the coffee.
    Coffee,
    /// Cups.
    Cups,
    /// Pulses of the coffee and its water.
    Drink,
    /// Pulses of the milk.
    Milk,
}

/// Content of a beverage for the counters.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    /// Coffee without anything.
    Black,
    /// Coffee and milk.
    Milky,
    /// Coffee counted without its water or milk.
    Plain,
    /// Milk or steam.
    Steam,
    /// Hot water, or a beverage that counts as such.
    Water,
}

impl Kind {
    /// Get the facts that follow from the kind.
    const fn facts(self) -> u16 {
        match self {
            Self::Black => HAS_COFFEE | IS_BLACK | IS_DRINK,
            Self::Milky => HAS_COFFEE | IS_MILKY,
            Self::Plain => HAS_COFFEE | IS_DRINK,
            Self::Steam | Self::Water => 0,
        }
    }

    /// Get the place of the counter behind the first one of all kinds.
    const fn place(self) -> u16 {
        match self {
            Self::Black | Self::Plain => 0,
            Self::Milky => 1,
            Self::Water => 2,
            Self::Steam => 3,
        }
    }

    /// Get the kind of a beverage with this `content`.
    const fn with(content: u8) -> Option<Self> {
        const BOTH: u8 = COFFEE | MILK;
        const LONG: u8 = COFFEE | WATER;
        match content {
            COFFEE => Some(Self::Black),
            MILK => Some(Self::Steam),
            WATER => Some(Self::Water),
            BOTH => Some(Self::Milky),
            LONG => Some(Self::Plain),
            _ => None,
        }
    }
}

/// What counts for a code.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Row {
    /// Counter above 2000, 0 for none.
    counter: u8,
    /// Kind of the beverage, `None` if it follows from the recipe.
    kind:    Option<Kind>,
    /// Content that has to be dispensed, and other traits. Without a content
    /// that of the recipe counts.
    traits:  u8,
}

impl Row {
    /// Code without a beverage.
    const NONE: Self = Self { counter: 0, kind: None, traits: 0 };

    /// Get what counts for `code`, `None` without a beverage.
    fn of(code: u8) -> Option<Self> {
        if NAMED.contains(&code) {
            return Some(NAMED_ROW);
        }
        CODES.get(usize::from(code.checked_sub(2)?)).copied().filter(|&row| row != Self::NONE)
    }
}

/// Add `count` to the counter with `number`.
fn add(ledger: &mut Ledger, number: u16, count: u32) { ledger.add(Parameter::new(number), count); }

/// Get the bits of `sets` that apply.
fn union<T, const N: usize>(sets: [(bool, T); N]) -> T
where
    T: BitOr<Output = T> + Default,
{
    sets.into_iter().filter_map(|(applies, bits)| applies.then_some(bits)).fold(T::default(), BitOr::bitor)
}

/// Count a `beverage` if it is complete.
pub fn count(ledger: &mut Ledger, beverage: &Beverage, drawn: Drawn) {
    let recipe = &beverage.recipe;
    let code = beverage.code;
    let Some(row) = Row::of(code) else { return };
    let is_iced = ICED.contains(&code);
    let content = match row.traits & (COFFEE | MILK | WATER) {
        0 => union([
            (recipe.coffee > Millilitres::ZERO, COFFEE),
            (recipe.milk > 0, MILK),
            (recipe.water > Millilitres::ZERO && !is_iced, WATER),
        ]),
        needed => needed,
    };
    let dispensed = union([
        (drawn.coffee >= FEWEST_WATER, COFFEE),
        (drawn.milk >= FEWEST_STEAM, MILK),
        (drawn.water >= FEWEST_WATER, WATER),
    ]);
    if content == 0 || content & !dispensed != 0 {
        return;
    }
    let is_double = match row.traits & (SINGLE | DOUBLE) {
        0 => recipe.is_double,
        cups => cups == DOUBLE,
    };
    let cups = if is_double { 2_u32 } else { 1 };
    let kind = row.kind.or_else(|| Kind::with(content));
    let is_cold = beverage.is_cold();
    let facts = kind.map_or(0, Kind::facts)
        | union([(is_iced, IS_ICED), (is_cold, IS_COLD), (!is_cold, IS_WARM), (ledger.is_scaled(), IS_OVERDUE)]);
    for (counter, unit, needed) in COUNTERS {
        if facts & needed == needed {
            ledger.add(counter, match unit {
                Unit::Coffee => drawn.coffee,
                Unit::Cups => cups,
                Unit::Drink => drawn.coffee.saturating_add(drawn.water),
                Unit::Milk => drawn.milk,
            });
        }
    }
    if let Some(place) = kind.map(Kind::place) {
        add(ledger, place.saturating_add(2_000), cups);
    }
    if recipe.to_go > 0 {
        add(ledger, 2_041, cups);
    }
    if NAMED.contains(&code) {
        add(ledger, u16::from(code.saturating_sub(*NAMED.start())).saturating_add(2_035), cups);
    } else if row.counter > 0 {
        add(ledger, u16::from(row.counter).saturating_add(2_000), cups);
    } else {
        // It has no counter of its own.
    }
    match recipe.profile & !LEARNED {
        0 => {},
        1 => add(ledger, 4_002, cups),
        _ => add(ledger, 4_003, cups),
    }
}

#[cfg(test)]
mod tests {
    use super::{Drawn, count};
    use crate::{beverage::Beverage, ledger::Ledger};
    use alloc::vec::Vec;
    use core::iter;
    use ecam_model::{
        command::Recipe,
        record::{Parameter, Record},
        settings::Settings,
        units::{Milligrams, Millilitres},
    };

    /// Count a beverage and get the changes.
    fn records(code: u8, recipe: Recipe, drawn: Drawn) -> Vec<Record> {
        let mut ledger = Ledger::new(&Settings::default());
        let beverage = Beverage { code, recipe };
        count(&mut ledger, &beverage, drawn);
        iter::from_fn(|| ledger.take()).collect()
    }

    #[test]
    fn a_coffee_counts_with_its_water() {
        let dose = Some(Milligrams::new(10_500));
        let recipe = Recipe { aroma: 3, coffee: Millilitres::new(40), cups: 1, dose, size: 4, ..Recipe::default() };
        let add = |number, sum| Record::Add(Parameter::new(number), sum);
        let list = records(3, recipe, Drawn { coffee: 90, ..Drawn::default() });
        for record in [add(2_000, 1), add(2_004, 1), add(2_009, 1), add(3_004, 90), add(7_026, 1)] {
            assert!(list.contains(&record), "{record:?} in {list:?}");
        }
    }

    #[test]
    fn a_drink_to_go_counts_as_the_drink_itself() {
        let recipe = Recipe { coffee: Millilitres::new(40), is_fixed: true, milk: 90, to_go: 1, ..Recipe::default() };
        let add = |number, sum| Record::Add(Parameter::new(number), sum);
        let list = records(0x0E, recipe, Drawn { coffee: 90, milk: 40, water: 0 });
        for record in [add(2_001, 1), add(2_014, 1), add(2_041, 1), add(3_005, 90), add(3_006, 40)] {
            assert!(list.contains(&record), "{record:?} in {list:?}");
        }
    }

    #[test]
    fn hardly_any_coffee_does_not_count() {
        let recipe = Recipe { coffee: Millilitres::new(40), ..Recipe::default() };
        assert!(records(2, recipe, Drawn { coffee: 35, ..Drawn::default() }).is_empty(), "ended early");
    }
}
