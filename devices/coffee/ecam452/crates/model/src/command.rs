//! Commands of the control board and the radio module.

use crate::units::{Milligrams, Millilitres};

/// Action of a command.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Action {
    /// Only check the recipe.
    Check,
    /// Continue, or end the current part.
    Confirm,
    /// Start and let the user end each part to learn its amount.
    Learn,
    /// Go on with more of the same.
    More,
    /// Nothing, or an action that the firmware does not know.
    #[default]
    None,
    /// Start.
    Start,
    /// Start only if the recipe has no warnings.
    StartChecked,
    /// Stop.
    Stop,
}

/// Command to the running program.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Command {
    /// Action.
    pub action: Action,
    /// Number of the beverage or program.
    pub code:   u8,
    /// Result of the check of the recipe, bits of the status frame, 0 for a
    /// good one.
    pub errors: u8,
    /// Number of the action. 9 leaves the rinse out that a beverage asks for.
    pub number: u8,
    /// Recipe with only valid values, `None` if it is missing or invalid.
    pub recipe: Option<Recipe>,
}

/// Recipe of a beverage.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[expect(clippy::struct_excessive_bools, reason = "each is a parameter of the telegram")]
pub struct Recipe {
    /// Strength of the coffee, parameter 2, only for the statistics.
    pub aroma:        u8,
    /// Coffee of each brewing.
    pub coffee:       Millilitres,
    /// Whether the coffee comes before the milk.
    pub coffee_first: bool,
    /// Number of brewings.
    pub cups:         u8,
    /// Dose to grind for each brewing, `None` for coffee that is already
    /// ground.
    pub dose:         Option<Milligrams>,
    /// Whether it is a double beverage, parameter 8, only for the statistics.
    pub is_double:    bool,
    /// Whether the coffee has temperatures of its own instead of those of the
    /// settings.
    pub is_fixed:     bool,
    /// Milk time in tenths of a second.
    pub milk:         u16,
    /// Whether the brew unit is rinsed first.
    pub pre_rinse:    bool,
    /// Profile of the user, parameter 29, bit 7 for learned amounts.
    pub profile:      u8,
    /// Size, parameter 27, only for the statistics.
    pub size:         u8,
    /// Profile of the hot water, 0 to 3.
    pub tea:          u8,
    /// Size of the travel mug, parameter 32, only for the statistics.
    pub to_go:        u8,
    /// Hot water.
    pub water:        Millilitres,
}
