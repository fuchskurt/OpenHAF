//! Programs with their numbers in the frames.

use crate::{
    beverage::{Beverage, Part},
    phase::Codes,
    steps::{
        Step,
        coffee::Coffee,
        flush::{Flush, Purpose},
        milk::Milk,
        repair::Trouble,
        water::Pour,
    },
};

/// Position in a beverage.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Course {
    /// Number of the current part.
    pub index:       usize,
    /// Whether the user ends each part to learn its amount.
    pub is_learning: bool,
}

/// Program with movements, water or heat.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Program {
    /// Beverage.
    Beverage(Course),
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
    /// Get the function code of the status frame.
    pub const fn function(self, beverage: &Beverage) -> u8 {
        match self {
            Self::Beverage(_) => beverage.code,
            Self::Cleaning => 0x6E,
            Self::Descaling => 0x6F,
            Self::Emptying => 0x74,
            Self::Exercise => 0x79,
            Self::Filling => 0x6C,
            Self::Filter => 0x71,
            Self::Repair(Trouble::Blocked) => 0x70,
            Self::Repair(Trouble::Missing) => 0x73,
            Self::Repair(Trouble::NoWater) => 0x75,
            Self::Rinse => 0x6D,
            Self::SwitchOff => 0x6B,
            Self::SwitchOn => 0x6A,
        }
    }

    /// Whether the user ends each part to learn its amount.
    pub const fn is_learning(self) -> bool { matches!(self, Self::Beverage(course) if course.is_learning) }

    /// Whether an early end must not lead to a beverage: the circuit is empty
    /// or has solution in it.
    pub const fn leaves_off(self) -> bool { matches!(self, Self::Descaling | Self::Emptying | Self::Filling) }

    /// Get the numbers of `codes` in this program.
    pub fn number(self, beverage: &Beverage, codes: Codes) -> Codes {
        let Codes { mut step, mut sub } = codes;
        if let Self::Beverage(Course { index, is_learning }) = self {
            let previous = index.checked_sub(1).and_then(|before| beverage.part(before));
            if step == Codes::PREPARING && matches!(previous, Some(Part::Coffee | Part::Milk | Part::Water)) {
                step = Codes::FINISHING;
            }
            if beverage.part(index) == Some(Part::Dilution) {
                sub = sub.wrapping_add(match beverage.code {
                    0x29 => 0x78,
                    0x2F => 0xA0,
                    _ => 0,
                });
            }
            if is_learning {
                step = learning(step);
            }
        }
        Codes { step, sub }
    }

    /// Get the state for the radio module.
    pub fn state(self, beverage: &Beverage) -> u8 {
        match self {
            Self::Beverage(course) => match beverage.part(course.index) {
                Some(Part::Milk) if beverage.code == 0x26 => 5,
                Some(Part::Milk) => 0x0A,
                Some(Part::PreRinse) if beverage.is_cold() => 0x1C,
                Some(Part::PreRinse) => 0x1D,
                Some(Part::Water) => 0x0B,
                Some(Part::Coffee | Part::Dilution) | None => 7,
            },
            Self::Cleaning => 0x0C,
            Self::Descaling => 4,
            Self::Emptying => 0x0F,
            Self::Exercise => 0x1F,
            Self::Filling | Self::Filter => 0x0E,
            Self::Repair(Trouble::Blocked) => 6,
            Self::Repair(Trouble::Missing) => 0x1E,
            Self::Repair(Trouble::NoWater) => 7,
            Self::Rinse => 8,
            Self::SwitchOff => 2,
            Self::SwitchOn => 1,
        }
    }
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

/// Get the step code while the user teaches the amounts.
const fn learning(step: u8) -> u8 {
    match step {
        1 => 0x0F,
        3 => 0x10,
        4 => 0x11,
        5 => 0x12,
        6 => 0x13,
        8 => 0x14,
        9 => 0x15,
        0x0A => 0x16,
        0x0B => 0x17,
        0x0C => 0x18,
        0x0E => 0x19,
        0x1A => 0x1B,
        _ => 0,
    }
}
