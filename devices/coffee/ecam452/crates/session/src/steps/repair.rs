//! Ways out of a fault of the brew unit or the water circuit.

use crate::{
    phase::{Codes, Next, OUTLET_PATH, Phase},
    steps::Context,
};
use ecam_model::{
    demand::{Amount, Pattern, Stroke},
    units::Millilitres,
};

/// Water in ml that shows a working pump.
pub const PRIMING: Millilitres = Millilitres::new(38);
/// Presses of a brew unit that reports pressure too early.
const PRESSES: u8 = 3;
/// Position in encoder edges in which the brew unit can be taken out.
const PARKED: u16 = 143;

/// Fault to repair.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trouble {
    /// Something is in the way of the brew unit.
    Blocked,
    /// The brew unit finds no pressure at its end, or is missing.
    Missing,
    /// No water flows.
    NoWater,
}

/// Step of the repair.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Repair {
    /// Wait for the user, who looks for the reason why no water flows.
    Ask,
    /// Wait until the user has taken the tank out, behind which the brew unit
    /// is, and has put it back.
    Fit,
    /// Move the brew unit home before the press with this number.
    Home(u8),
    /// Move the brew unit home to find its position.
    Locate,
    /// Move the brew unit to where it can be taken out.
    Park,
    /// Press the brew unit, for the time with this number.
    Press(u8),
    /// Fill the water circuit.
    Prime,
    /// Move the brew unit home to end the repair.
    Return,
    /// Move the brew unit to where it stays in standby.
    Stow,
}

impl Repair {
    /// Get what follows a press that finds pressure too early, `None` for
    /// another step.
    pub const fn blocked(self, seen: &Context) -> Option<Self> {
        let Self::Press(number) = self else { return None };
        Some(if number < PRESSES { Self::Home(number.saturating_add(1)) } else { Self::last(seen) })
    }

    /// Get the numbers of the step.
    pub const fn codes(self) -> Codes {
        match self {
            Self::Ask => Codes::new(Codes::WAITING, 0),
            Self::Fit => Codes::new(1, 4),
            Self::Home(_) => Codes::new(2, 2),
            Self::Park | Self::Return | Self::Stow => Codes::new(2, 3),
            Self::Locate | Self::Press(_) => Codes::new(2, 1),
            Self::Prime => Codes::new(0x0A, 0),
        }
    }

    /// Get the first step for `trouble`.
    pub const fn first(trouble: Trouble, seen: &Context) -> Self {
        match trouble {
            Trouble::Blocked => Self::Home(1),
            Trouble::Missing if seen.stroke.is_none() => Self::Locate,
            Trouble::Missing => Self::Park,
            Trouble::NoWater => Self::Ask,
        }
    }

    /// Get the last movement after the presses.
    const fn last(seen: &Context) -> Self { if seen.is_leaving { Self::Stow } else { Self::Return } }

    /// Whether water comes from the outlet.
    pub const fn needs_spout(self) -> bool { matches!(self, Self::Prime) }

    /// Get what follows the step.
    pub const fn next(self, seen: &Context) -> Next<Self> {
        Next::Go(match self {
            Self::Ask => Self::Prime,
            Self::Home(number) => Self::Press(number),
            Self::Locate => Self::Park,
            Self::Park => Self::Fit,
            Self::Press(_) => Self::last(seen),
            Self::Fit | Self::Prime | Self::Return | Self::Stow => return Next::Done,
        })
    }

    /// Get the demand of the step.
    pub const fn phase(self, seen: &Context) -> Phase {
        match self {
            Self::Ask | Self::Fit => Phase::ASK,
            Self::Home(_) | Self::Locate | Self::Return => Phase::moving(Stroke::Home),
            Self::Park if seen.stroke.is_none() => Phase::moving(Stroke::Move(PARKED)),
            Self::Press(_) => Phase::moving(Stroke::Press),
            Self::Park | Self::Stow => Phase::moving(Stroke::Park),
            Self::Prime => Phase::pump(Pattern::Retry, Amount::Volume(PRIMING)).with_valves(OUTLET_PATH),
        }
    }
}
