//! Check whether water and grounds container are enough for a recipe.

use crate::machine::Machine;
use core::ops::RangeInclusive;
use ecam_model::{
    command::Recipe,
    units::{Milligrams, Millilitres},
    view::Chamber,
};
use ecam_settings::{id::Id, parameters::Parameters};

/// The water in the tank may not be enough.
pub const WATER_LOW: u8 = 0x02;
/// The grounds do not fit into the container.
pub const GROUNDS_FULL: u8 = 0x04;
/// The recipe needs more water than the tank holds.
pub const TOO_LARGE: u8 = 0x10;

/// Codes of the cold beverages.
const COLD: RangeInclusive<u8> = 0x32..=0x36;
/// Dose in milligrams for one encoder edge of thickness.
const DOSE_PER_EDGE: u16 = 237;
/// Thickness in encoder edges that is assumed for ground coffee.
const POWDER: u16 = 59;
/// Content of the grounds container that is full, in encoder edges.
const FULL: u32 = 562;
/// Water in millilitres that evaporates before each brewing.
const LOST: u16 = 11;
/// Water in millilitres that evaporates before hot water.
const LOST_WATER: u16 = 6;
/// Water in millilitres for the rinse with cold water.
const COLD_RINSE: u16 = 40;
/// Water in millilitres for the rinse with hot water.
const HOT_RINSE: u16 = 50;
/// Volume in millilitres below which a coffee is small.
const SMALL: u16 = 80;
/// Volume in millilitres that a tank with a low level still has.
const RESERVE: u16 = 250;
/// The same if the coffee comes before milk.
const RESERVE_FOR_MILK: u16 = 160;

/// Get the errors of a valid `recipe`, the rule 0x0800351A of the original.
pub fn errors(recipe: &Recipe, machine: &Machine<'_>, parameters: &Parameters) -> u8 {
    let mut errors = 0;
    let total = need(recipe, machine.view.chamber, machine.view.function);
    let edges = recipe.dose.map_or(POWDER, thickness);
    if recipe.coffee > Millilitres::ZERO && !has_room(parameters.get(Id::GROUNDS), recipe.cups, edges) {
        errors |= GROUNDS_FULL;
    }
    let tank = machine.report.tank;
    let (left, room) = (tank.left.get(), tank.capacity.get());
    let is_short = if left > RESERVE {
        left < total
    } else {
        total > RESERVE || left < total && total > RESERVE_FOR_MILK && recipe.milk > 0 && recipe.coffee_first
    };
    if machine.observation.inputs.is_full_sure && left < room && is_short {
        errors |= WATER_LOW;
    }
    if room < total {
        errors |= TOO_LARGE;
    }
    errors
}

/// Whether `cups` with a thickness of `edges` fit into a container with
/// `grounds`.
fn has_room(grounds: u32, cups: u8, edges: u16) -> bool {
    let needed = u32::from(edges).saturating_mul(cups.into());
    grounds < FULL && needed < FULL.saturating_add(POWDER.into()).saturating_sub(grounds)
}

/// Get the water in millilitres that coffee with a thickness of `edges` holds
/// back.
fn held(edges: u16) -> u16 { edges.saturating_mul(75).wrapping_shr(8).clamp(2, 26) }

/// Whether the coffee is so small that a cold brew unit cools it.
fn is_small(recipe: &Recipe) -> bool {
    let Some(dose) = recipe.dose.filter(|_| recipe.coffee > Millilitres::ZERO && recipe.water == Millilitres::ZERO)
    else {
        return false;
    };
    let cup = recipe.coffee.get().saturating_add(held(thickness(dose)));
    (1..SMALL).contains(&cup.saturating_mul(recipe.cups.into()))
}

/// Get the water in millilitres that `recipe` takes from the tank while the
/// machine runs the `function`.
fn need(recipe: &Recipe, chamber: Chamber, function: u8) -> u16 {
    let extra = |amount: Millilitres, more: u16| {
        if amount == Millilitres::ZERO { 0 } else { amount.get().saturating_add(more) }
    };
    let edges = recipe.dose.map_or(POWDER, thickness);
    let coffee = extra(recipe.coffee, held(edges).saturating_add(LOST)).saturating_mul(recipe.cups.into());
    let rinse = match (recipe.pre_rinse, COLD.contains(&function), chamber) {
        (true, true, Chamber::Hot) => COLD_RINSE,
        (true, false, Chamber::Cold) if is_small(recipe) => HOT_RINSE,
        (true | false, ..) => 0,
    };
    coffee
        .saturating_add(extra(recipe.water, LOST_WATER))
        .saturating_add(recipe.milk.wrapping_shr(4))
        .saturating_add(rinse)
}

/// Get the thickness of `dose` in encoder edges.
const fn thickness(dose: Milligrams) -> u16 { dose.get().wrapping_div(DOSE_PER_EDGE) }

#[cfg(test)]
mod tests {
    use super::{Chamber, Milligrams, Millilitres, Recipe, errors};
    use crate::test_support::Bench;
    use ecam_model::report::Tank;
    use ecam_settings::{id::Id, parameters::Parameters};

    /// Get the errors of `recipe` with `left` ml of 710 ml and `grounds` in
    /// the container.
    fn check(recipe: &Recipe, left: u16, grounds: u32, (chamber, function): (Chamber, u8)) -> u8 {
        let mut bench = Bench::default();
        bench.view.chamber = chamber;
        bench.view.function = function;
        bench.report.tank = Tank { capacity: Millilitres::new(710), left: Millilitres::new(left) };
        let mut parameters = Parameters::default();
        assert_eq!(parameters.set(Id::GROUNDS, grounds), Ok(()), "some grounds");
        errors(recipe, &bench.machine(), &parameters)
    }

    /// Get a coffee with 44 edges, which holds 12 ml and loses 11 ml.
    fn coffee(volume: u16, cups: u8) -> Recipe {
        let dose = Some(Milligrams::new(10_500));
        Recipe { coffee: Millilitres::new(volume), cups, dose, ..Recipe::default() }
    }

    #[test]
    fn a_coffee_takes_more_than_its_volume() {
        let ready = (Chamber::Warm, 0x67);
        for (volume, cups, left, expected) in [
            (277, 1, 301, 0),
            (278, 1, 300, 2),
            (227, 1, 250, 0),
            (228, 1, 250, 2),
            (227, 1, 0, 0),
            (102, 2, 249, 0),
            (103, 2, 249, 2),
            (330, 2, 710, 0),
            (333, 2, 710, 0x10),
        ] {
            assert_eq!(check(&coffee(volume, cups), left, 0, ready), expected, "{cups} x {volume} ml, {left} ml left");
        }
    }

    #[test]
    fn milk_after_coffee_needs_more_reserve() {
        let ready = (Chamber::Warm, 0x67);
        let latte = Recipe { coffee_first: true, milk: 320, ..coffee(118, 1) };
        assert_eq!(check(&latte, 160, 0, ready), 2, "161 ml with 20 ml for the steam");
        assert_eq!(check(&latte, 161, 0, ready), 0, "it is enough");
        assert_eq!(check(&Recipe { coffee_first: false, ..latte }, 160, 0, ready), 0, "milk first");
        assert_eq!(check(&Recipe { milk: 304, ..latte }, 0, 0, ready), 0, "160 ml are the reserve");
    }

    #[test]
    fn a_rinse_takes_water_only_if_it_is_needed() {
        let small = Recipe { pre_rinse: true, water: Millilitres::ZERO, ..coffee(40, 1) };
        let large = Recipe { pre_rinse: true, ..coffee(68, 1) };
        for (recipe, state, takes) in [
            (small, (Chamber::Cold, 0x67), 50),
            (small, (Chamber::Warm, 0x67), 0),
            (small, (Chamber::Hot, 0x67), 0),
            (small, (Chamber::Hot, 0x32), 40),
            (small, (Chamber::Cold, 0x36), 0),
            (large, (Chamber::Cold, 0x67), 0),
            (Recipe { pre_rinse: false, ..small }, (Chamber::Cold, 0x67), 0),
        ] {
            let need = super::need(&recipe, state.0, state.1);
            assert_eq!(need.strict_sub(recipe.coffee.get()).strict_sub(23), takes, "{state:?}");
        }
    }

    #[test]
    fn grounds_need_their_place() {
        let ready = (Chamber::Warm, 0x67);
        assert_eq!(check(&coffee(40, 1), 710, 561, ready), 0, "a container with a little room takes 59 edges");
        assert_eq!(check(&coffee(40, 1), 710, 562, ready), 4, "a full one takes nothing");
        assert_eq!(check(&coffee(40, 2), 710, 532, ready), 0, "88 of 89 edges");
        assert_eq!(check(&coffee(40, 2), 710, 533, ready), 4, "88 of 88 edges");
        let water = Recipe { water: Millilitres::new(100), ..Recipe::default() };
        assert_eq!(check(&water, 710, 563, ready), 0, "hot water needs none");
    }
}
