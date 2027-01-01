//! Programs of the machine.

use crate::{
    beverage::Part,
    steps::{
        Step,
        coffee::Coffee,
        flush::{Flush, Purpose},
        milk::Milk,
        repair::Trouble,
        water::Pour,
    },
};
use ecam_model::view::Function;

/// Program with movements, water or heat.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Program {
    /// Beverage, at its part with this number.
    Beverage(usize),
    /// Cleaning of the milk circuit.
    Cleaning,
    /// Descaling.
    Descaling,
    /// Emptying of the water circuit.
    Emptying,
    /// Removal of the brew unit.
    Exercise,
    /// First filling.
    Filling,
    /// Activation of the water filter.
    Filter,
    /// Repair after a fault.
    Repair(Trouble),
    /// Rinse of the brew unit.
    Rinse,
    /// Switching off.
    SwitchOff,
    /// Switching on.
    SwitchOn,
}

impl Program {
    /// Get the function of the state.
    pub const fn function(self) -> Function {
        match self {
            Self::Beverage(_) => Function::Drink,
            Self::Cleaning => Function::Cleaning,
            Self::Descaling => Function::Descaling,
            Self::Emptying => Function::Emptying,
            Self::Exercise => Function::Removal,
            Self::Filling => Function::Filling,
            Self::Filter => Function::Filter,
            Self::Repair(Trouble::Blocked) => Function::Blocked,
            Self::Repair(Trouble::Missing) => Function::Missing,
            Self::Repair(Trouble::NoWater) => Function::NoWater,
            Self::Rinse => Function::Rinse,
            Self::SwitchOff => Function::SwitchOff,
            Self::SwitchOn => Function::SwitchOn,
        }
    }

    /// Whether an early end must not lead to a beverage: the circuit is empty
    /// or has solution in it.
    pub const fn leaves_off(self) -> bool { matches!(self, Self::Descaling | Self::Emptying | Self::Filling) }
}

/// Get the first step of `part`. `is_loaded` tells whether an interrupted
/// grinding left coffee in the brew unit.
pub const fn start(part: Part, is_loaded: bool) -> Step {
    match part {
        Part::Coffee if is_loaded => Step::Coffee(Coffee::Clear),
        Part::Coffee => Step::Coffee(Coffee::Home),
        Part::Dilution => Step::Flush(Flush::new(Purpose::Dilution)),
        Part::Milk => Step::Milk(Milk::Warm),
        Part::PreRinse => Step::Flush(Flush::new(Purpose::PreRinse)),
        Part::Water => Step::Water(Pour::Warm),
    }
}
