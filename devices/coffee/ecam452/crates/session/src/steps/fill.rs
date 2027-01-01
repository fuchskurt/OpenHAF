//! First filling of the water circuit.

use crate::{
    phase::{Next, OUTLET_PATH, Phase, SPOUT_PATH},
    steps::Context,
};
use ecam_model::{
    demand::{Amount, Pattern, Stroke, Valves},
    observation::Accessory,
    units::Millilitres,
    view::Step as Shown,
};

/// Water for both ways.
const MAIN: Millilitres = Millilitres::new(100);
/// Longest time in ms for the water of both ways.
const MAIN_TIME: u32 = 55_000;
/// Water for the outlet alone.
const LAST: Millilitres = Millilitres::new(20);
/// Longest time in ms for the water of the outlet.
const LAST_TIME: u32 = 5_500;
/// Pause in ms at the end.
const PAUSE: u32 = 2_000;

/// Step of the first filling.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fill {
    /// Wait until the user has filled the tank and fitted the spout.
    Ask,
    /// Move the brew unit home.
    Home,
    /// Fill the outlet.
    Last,
    /// Fill both ways.
    Main,
    /// Pause with closed valves.
    Rest,
    /// Wait until the EEPROM knows that the machine is filled.
    Store,
}

impl Fill {
    /// Whether the user has done what the step waits for.
    pub const fn is_prepared(self, seen: &Context) -> bool {
        !matches!(self, Self::Ask) || (!seen.is_water_low && matches!(seen.accessory, Accessory::Spout))
    }

    /// Whether the filling begins again if the spout is not at the outlet.
    pub const fn needs_spout(self) -> bool { matches!(self, Self::Home | Self::Main) }

    /// Get what follows the step.
    pub const fn next(self, seen: &Context) -> Next<Self> {
        Next::Go(match self {
            // Only a brew unit at its upper switch moves.
            Self::Ask if !seen.is_pressed => Self::Main,
            Self::Ask => Self::Home,
            Self::Home => Self::Main,
            Self::Last => Self::Rest,
            Self::Main => Self::Last,
            Self::Rest => Self::Store,
            Self::Store => return Next::Done,
        })
    }

    /// Get the demand of the step.
    pub const fn phase(self) -> Phase {
        match self {
            Self::Ask => Phase::ASK,
            Self::Home => Phase::moving(Stroke::Home),
            Self::Last => prime(LAST, LAST_TIME, SPOUT_PATH),
            Self::Main => prime(MAIN, MAIN_TIME, OUTLET_PATH),
            Self::Rest => Phase::wait(PAUSE),
            Self::Store => Phase::STORE,
        }
    }

    /// Get what the step does for the state.
    pub const fn shown(self) -> Shown {
        match self {
            Self::Ask => Shown::Wait,
            Self::Home => Shown::Move,
            Self::Last | Self::Main => Shown::Rinse,
            Self::Rest => Shown::Finish,
            Self::Store => Shown::Store,
        }
    }

    /// Get what follows when the water of the step does not end in order.
    pub const fn unfinished(self) -> Option<Self> {
        match self {
            Self::Last => Some(Self::Rest),
            Self::Main => Some(Self::Ask),
            Self::Ask | Self::Home | Self::Rest | Self::Store => None,
        }
    }
}

/// Pump `volume` for at most `limit` ms.
const fn prime(volume: Millilitres, limit: u32, valves: Valves) -> Phase {
    Phase::pump(Pattern::Prime, Amount::Volume(volume)).with_limit(limit).with_valves(valves)
}
