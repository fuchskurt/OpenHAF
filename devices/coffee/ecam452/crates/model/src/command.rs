//! Commands of the display board and the radio module.

use crate::{
    units::{Milligrams, Millilitres},
    view::Function,
};

/// Drink to make.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Brew {
    /// Code of the drink in the program.
    pub code:   u8,
    /// Number of the drink for both other boards.
    pub drink:  u8,
    /// Recipe with only valid values.
    pub recipe: Recipe,
}

/// Command to the machine.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Command {
    /// Make a drink.
    Brew(Brew),
    /// Go on, or end the current part.
    Confirm,
    /// More of the same.
    More,
    /// Start a program.
    Run(Function),
    /// End the program.
    Stop,
}

/// Recipe of a beverage.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[expect(clippy::struct_excessive_bools, reason = "each is a fact of its own")]
pub struct Recipe {
    /// Coffee of each brewing.
    pub coffee:       Millilitres,
    /// Whether the coffee comes before the milk.
    pub coffee_first: bool,
    /// Number of brewings.
    pub cups:         u8,
    /// Dose to grind for each brewing, `None` for coffee that is already
    /// ground.
    pub dose:         Option<Milligrams>,
    /// Whether it counts as two.
    pub is_double:    bool,
    /// Whether the coffee has temperatures of its own instead of those of the
    /// settings, as with cold water.
    pub is_fixed:     bool,
    /// Whether it is for a travel mug.
    pub is_to_go:     bool,
    /// Milk time in tenths of a second.
    pub milk:         u16,
    /// Whether the brew unit is rinsed first if its temperature needs it.
    pub pre_rinse:    bool,
    /// Number of the profile from 1 on, only for the statistics.
    pub profile:      u8,
    /// Kind of the tea, 0 to 7. From 3 on its water has 96 °C.
    pub tea:          u8,
    /// Hot water.
    pub water:        Millilitres,
}
