//! Recipes: a list of parameters, each a number and its value.

pub mod errors;

#[cfg(test)] mod tests;

use core::ops::RangeInclusive;
use ecam_model::{
    command::Recipe,
    units::{Milligrams, Millilitres},
};

/// Beverages whose size is always [`POT`].
const POTS: RangeInclusive<u8> = 0x19..=0x22;
/// Size of these beverages.
const POT: u8 = 4;

/// Fault of a recipe.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fault {
    /// A parameter appears twice.
    Duplicate,
    /// A value is outside of its limits.
    Limit,
    /// The last value is incomplete.
    Truncated,
    /// There is no such parameter.
    Unknown,
}

/// Get the recipe of the beverage `code` with the parameter list `bytes`.
pub fn parse(code: u8, bytes: &[u8]) -> Result<Recipe, Fault> {
    let mut recipe = Recipe::default();
    let mut seen = 0_u64;
    let mut rest = bytes;
    while let Some((&id, tail)) = rest.split_first() {
        let (value, next) = value(id, tail)?;
        let bit = 1_u64.wrapping_shl(id.into());
        if seen & bit != 0 {
            return Err(Fault::Duplicate);
        }
        seen |= bit;
        if !is_valid(id, value) {
            return Err(Fault::Limit);
        }
        apply(&mut recipe, id, value);
        rest = next;
    }
    if POTS.contains(&code) {
        recipe.size = POT;
    }
    Ok(recipe)
}

/// Set the parameter `id` of `recipe`. The firmware has no use for the others.
fn apply(recipe: &mut Recipe, id: u8, value: u16) {
    match id {
        1 => recipe.coffee = Millilitres::new(value),
        2 => recipe.aroma = value.saturating_cast(),
        8 => recipe.is_double = value != 0,
        9 => recipe.milk = value,
        12 => recipe.coffee_first = value != 0,
        13 => recipe.tea = value.saturating_cast(),
        15 => recipe.water = Millilitres::new(value),
        27 => recipe.size = value.saturating_cast(),
        29 => recipe.profile = value.saturating_cast(),
        30 => recipe.cups = value.saturating_cast(),
        31 => recipe.is_fixed = value != 0,
        32 => recipe.to_go = value.saturating_cast(),
        // In steps of 100 mg. 0 is ground coffee, as is a missing dose.
        34 => recipe.dose = (value != 0).then_some(Milligrams::new(value.saturating_mul(100))),
        39 => recipe.pre_rinse = value == 1,
        _ => {},
    }
}

/// Whether `value` is within the limits of the parameter `id`.
const fn is_valid(id: u8, value: u16) -> bool {
    match id {
        0 | 16 | 18 => value <= 2,
        1 | 15 => value <= 1_000,
        2 | 30 => value <= 6,
        4 => value <= 4,
        8 | 12 | 33 => value <= 1,
        9 => matches!(value, 0 | 30..=1_800),
        11 => value <= 100,
        13 | 31 => value <= 3,
        20 => value == 0,
        34 => value <= 140,
        _ => true,
    }
}

/// Split the value of the parameter `id` from `bytes`.
fn value(id: u8, bytes: &[u8]) -> Result<(u16, &[u8]), Fault> {
    match id {
        1 | 9 | 15 => {
            let (&value, rest) = bytes.split_first_chunk().ok_or(Fault::Truncated)?;
            Ok((u16::from_be_bytes(value), rest))
        },
        0..=39 => {
            let (&value, rest) = bytes.split_first().ok_or(Fault::Truncated)?;
            Ok((value.into(), rest))
        },
        _ => Err(Fault::Unknown),
    }
}
