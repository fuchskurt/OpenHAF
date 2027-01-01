//! Beverage: its recipe as an ordered list of parts.

use core::{iter, ops::RangeInclusive};
use ecam_model::{
    command::Recipe,
    observation::Accessory,
    units::{Milligrams, Millilitres},
    view::Chamber,
};

/// Codes of the beverages.
const BEVERAGES: RangeInclusive<u8> = 0x02..=0x60;
/// Codes of the cold beverages.
const COLD: RangeInclusive<u8> = 0x32..=0x36;
/// Dose in mg for one encoder edge of thickness.
pub const DOSE_PER_EDGE: u16 = Milligrams::EDGE.get();
/// Most cups of a recipe.
const MOST_CUPS: u8 = 6;
/// Volume in ml from which a coffee warms a cold brew unit by itself.
const SMALL: u16 = 80;

/// Way of brewing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Brewing {
    /// Cold water, slowly.
    Cold,
    /// At once, without pre-infusion.
    Direct,
    /// A large amount at a low flow, without pre-infusion.
    Pot,
    /// Pre-infusion with a slow pump.
    Slow,
    /// Pre-infusion at full flow.
    Usual,
}

/// Part of a beverage.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    /// One brewing.
    Coffee,
    /// Hot water through the brew unit.
    Dilution,
    /// Milk or steam.
    Milk,
    /// Rinse of the brew unit.
    PreRinse,
    /// Hot water from the spout.
    Water,
}

/// Beverage.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Beverage {
    /// Number of the beverage.
    pub code:   u8,
    /// Recipe.
    pub recipe: Recipe,
}

impl Beverage {
    /// Whether the accessory for `part` is at the outlet.
    pub const fn accepts(&self, part: Part, accessory: Accessory) -> bool {
        match part {
            Part::Coffee | Part::Dilution | Part::PreRinse => true,
            Part::Milk => match self.code {
                0x26 => matches!(accessory, Accessory::Spout),
                0x27 => is_cleaning(accessory),
                _ => matches!(accessory, Accessory::HotMilk | Accessory::ColdMilk),
            },
            Part::Water => matches!(accessory, Accessory::Spout),
        }
    }

    /// Get the way of brewing.
    pub const fn brewing(&self) -> Brewing {
        match self.code {
            0x05 | 0x2C => Brewing::Direct,
            0x06 => Brewing::Pot,
            0x07 | 0x14 => Brewing::Slow,
            0x32..=0x36 => Brewing::Cold,
            _ => Brewing::Usual,
        }
    }

    /// Whether the boiler stays off.
    pub fn is_cold(&self) -> bool { COLD.contains(&self.code) }

    /// Whether the coffee alone does not warm the brew unit.
    fn is_small(&self) -> bool {
        let recipe = &self.recipe;
        let Some(dose) = recipe.dose.filter(|_| recipe.water == Millilitres::ZERO) else { return false };
        // nonzero: a constant.
        let cup = recipe.coffee.saturating_add(held(dose.get().wrapping_div(DOSE_PER_EDGE)));
        let has_coffee = recipe.coffee > Millilitres::ZERO;
        let volume = if has_coffee { cup.get().saturating_mul(recipe.cups.into()) } else { 0 };
        (1..SMALL).contains(&volume)
    }

    /// Whether the brew unit has to be rinsed first because of the temperature
    /// of its `chamber`.
    pub fn needs_rinse(&self, chamber: Chamber) -> bool {
        // Ground coffee is already in the brew unit.
        self.recipe.pre_rinse
            && self.recipe.dose.is_some()
            && match chamber {
                Chamber::Cold => !self.is_cold() && self.is_small(),
                Chamber::Hot => self.is_cold(),
                Chamber::Warm => false,
            }
    }

    /// Create from a command, `None` if it does not start a beverage.
    pub fn new(code: u8, recipe: Option<Recipe>) -> Option<Self> {
        recipe.filter(|_| BEVERAGES.contains(&code)).map(|valid| Self { code, recipe: valid })
    }

    /// Get the part with `index`, `None` after the last one.
    pub fn part(&self, index: usize) -> Option<Part> { self.parts().nth(index) }

    /// Get the parts in their order. A combination that the original does not
    /// know has none.
    pub fn parts(&self) -> impl Iterator<Item = Part> {
        let recipe = &self.recipe;
        let has_coffee = recipe.coffee > Millilitres::ZERO;
        let has_milk = recipe.milk > 0;
        let has_water = recipe.water > Millilitres::ZERO;
        let (before, has_brewing, after) =
            match (recipe.pre_rinse, recipe.coffee_first, has_coffee, has_milk, has_water) {
                (false, false, true, false, false) => ([None, None], true, None),
                (false, false, false, false, true) => ([Some(Part::Water), None], false, None),
                (false, false, true, false, true) => ([None, None], true, Some(Part::Dilution)),
                (false, false, false, true, false) => ([Some(Part::Milk), None], false, None),
                (false, false, true, true, false) => ([Some(Part::Milk), None], true, None),
                (true, false, true, false, false) => ([Some(Part::PreRinse), None], true, None),
                (true, false, true, true, false) => ([Some(Part::PreRinse), Some(Part::Milk)], true, None),
                // Ground coffee is already in the brew unit, and the water
                // would need it empty.
                (false, true, true, false, true) if recipe.dose.is_none() => ([None, None], true, Some(Part::Dilution)),
                (false, true, true, false, true) => ([Some(Part::Dilution), None], true, None),
                (false, true, true, true, false) => ([None, None], true, Some(Part::Milk)),
                (true, true, true, true, false) => ([Some(Part::PreRinse), None], true, Some(Part::Milk)),
                _ => ([None, None], false, None),
            };
        let cups = if has_brewing { recipe.cups.min(MOST_CUPS) } else { 0 };
        before.into_iter().flatten().chain(iter::repeat_n(Part::Coffee, cups.into())).chain(after)
    }

    /// Get the progress in percent with `percent` of the part `index` done.
    pub fn progress(&self, index: usize, percent: u8) -> u8 {
        let done = self.parts().take(index).map(|part| self.weight(part)).fold(0_u32, u32::saturating_add);
        let total = self.parts().map(|part| self.weight(part)).fold(0_u32, u32::saturating_add);
        let current = self.part(index).map_or(0, |part| self.weight(part));
        let sum = done.saturating_mul(100).saturating_add(current.saturating_mul(percent.into()));
        // nonzero: a recipe without weight has no parts.
        sum.checked_div(total).map_or(100, |share| share.min(100).saturating_cast())
    }

    /// Get the share of `part` in the progress.
    fn weight(&self, part: Part) -> u32 {
        match part {
            Part::Coffee => u32::from(self.recipe.coffee.get()).saturating_mul(2),
            Part::Dilution | Part::PreRinse | Part::Water => {
                u32::from(self.recipe.water.get()).saturating_mul(5).wrapping_div(2)
            },
            Part::Milk => self.recipe.milk.into(),
        }
    }
}

/// Whether `accessory` is a milk container in the cleaning position.
pub const fn is_cleaning(accessory: Accessory) -> bool {
    matches!(accessory, Accessory::HotMilkCleaning | Accessory::ColdMilkCleaning)
}

/// Get the water in ml that coffee of `thickness` holds back.
pub fn held(thickness: u16) -> Millilitres {
    let volume = thickness.saturating_mul(75).wrapping_div(256);
    Millilitres::new(volume.clamp(2, 26))
}
