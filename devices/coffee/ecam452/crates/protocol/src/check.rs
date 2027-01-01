//! Check whether water and grounds container are enough for a recipe.

use crate::machine::Machine;
use ecam_messages::request::Outcome;
use ecam_model::{
    command::Recipe,
    units::{Milligrams, Millilitres},
    view::Chamber,
};
use ecam_settings::{id::Id, parameters::Parameters};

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

/// Check whether the tank and the grounds container are enough for `recipe`.
/// One that needs more than a full tank starts and asks for water.
pub fn check(recipe: &Recipe, machine: &Machine<'_>, parameters: &Parameters) -> Outcome {
    let total = need(recipe, machine.view.chamber);
    let edges = recipe.dose.map_or(POWDER, thickness);
    let tank = machine.report.tank;
    let (left, room) = (tank.left.get(), tank.capacity.get());
    let is_short = if left > RESERVE {
        left < total
    } else {
        total > RESERVE || left < total && total > RESERVE_FOR_MILK && recipe.milk > 0 && recipe.coffee_first
    };
    if machine.observation.inputs.is_full_sure && left < room && is_short {
        Outcome::Water
    } else if recipe.coffee > Millilitres::ZERO && !has_room(parameters.get(Id::GROUNDS), recipe.cups, edges) {
        Outcome::Grounds
    } else {
        Outcome::Done
    }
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

/// Get the water in millilitres that `recipe` takes from the tank.
fn need(recipe: &Recipe, chamber: Chamber) -> u16 {
    let extra = |amount: Millilitres, more: u16| {
        if amount == Millilitres::ZERO { 0 } else { amount.get().saturating_add(more) }
    };
    let edges = recipe.dose.map_or(POWDER, thickness);
    let coffee = extra(recipe.coffee, held(edges).saturating_add(LOST)).saturating_mul(recipe.cups.into());
    let rinse = match (recipe.pre_rinse, recipe.is_fixed, chamber) {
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
    use super::{Chamber, Milligrams, Millilitres, Outcome, Recipe, check};
    use crate::test_support::Bench;
    use ecam_model::report::Tank;
    use ecam_settings::{id::Id, parameters::Parameters};

    /// Check `recipe` with `left` ml of 710 ml and `grounds` in the container.
    fn outcome(recipe: &Recipe, left: u16, grounds: u32) -> Outcome {
        let mut bench = Bench::default();
        bench.view.chamber = Chamber::Warm;
        bench.report.tank = Tank { capacity: Millilitres::new(710), left: Millilitres::new(left) };
        let mut parameters = Parameters::default();
        assert_eq!(parameters.set(Id::GROUNDS, grounds), Ok(()), "some grounds");
        check(recipe, &bench.machine(), &parameters)
    }

    /// Get a coffee with 44 edges, which holds 12 ml and loses 11 ml.
    fn coffee(volume: u16, cups: u8) -> Recipe {
        let dose = Some(Milligrams::new(10_500));
        Recipe { coffee: Millilitres::new(volume), cups, dose, ..Recipe::default() }
    }

    #[test]
    fn a_coffee_takes_more_than_its_volume() {
        for (volume, cups, left, is_enough) in [
            (277, 1, 301, true),
            (278, 1, 300, false),
            (227, 1, 250, true),
            (228, 1, 250, false),
            (227, 1, 0, true),
            (102, 2, 249, true),
            (103, 2, 249, false),
            (330, 2, 710, true),
            (333, 2, 710, true),
            (333, 2, 709, false),
        ] {
            let found = outcome(&coffee(volume, cups), left, 0);
            let expected = if is_enough { Outcome::Done } else { Outcome::Water };
            assert_eq!(found, expected, "{cups} x {volume} ml, {left} ml left");
        }
    }

    #[test]
    fn milk_after_coffee_needs_more_reserve() {
        let latte = Recipe { coffee_first: true, milk: 320, ..coffee(118, 1) };
        assert_eq!(outcome(&latte, 160, 0), Outcome::Water, "161 ml with 20 ml for the steam");
        assert_eq!(outcome(&latte, 161, 0), Outcome::Done, "it is enough");
        assert_eq!(outcome(&Recipe { coffee_first: false, ..latte }, 160, 0), Outcome::Done, "milk first");
        assert_eq!(outcome(&Recipe { milk: 304, ..latte }, 0, 0), Outcome::Done, "160 ml are the reserve");
    }

    #[test]
    fn a_rinse_takes_water_only_if_it_is_needed() {
        let small = Recipe { pre_rinse: true, ..coffee(40, 1) };
        let large = Recipe { pre_rinse: true, ..coffee(68, 1) };
        let cold = Recipe { is_fixed: true, ..small };
        for (recipe, chamber, takes) in [
            (small, Chamber::Cold, 50),
            (small, Chamber::Warm, 0),
            (small, Chamber::Hot, 0),
            (cold, Chamber::Hot, 40),
            (cold, Chamber::Cold, 0),
            (large, Chamber::Cold, 0),
            (Recipe { pre_rinse: false, ..small }, Chamber::Cold, 0),
        ] {
            let need = super::need(&recipe, chamber);
            assert_eq!(need.strict_sub(recipe.coffee.get()).strict_sub(23), takes, "{chamber:?}");
        }
    }

    #[test]
    fn grounds_need_their_place() {
        for (cups, grounds, has_room) in [(1, 561, true), (1, 562, false), (2, 532, true), (2, 533, false)] {
            let expected = if has_room { Outcome::Done } else { Outcome::Grounds };
            assert_eq!(outcome(&coffee(40, cups), 710, grounds), expected, "{cups} cups with {grounds}");
        }
        let water = Recipe { water: Millilitres::new(100), ..Recipe::default() };
        assert_eq!(outcome(&water, 710, 563), Outcome::Done, "hot water needs none");
        assert_eq!(outcome(&coffee(300, 1), 100, 562), Outcome::Water, "water comes first");
    }
}
