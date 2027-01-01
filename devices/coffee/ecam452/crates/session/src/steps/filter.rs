//! Activation of a new water filter.

use crate::phase::{Next, OUTLET_PATH, Phase};
use ecam_model::{
    demand::{Amount, Pattern},
    units::Millilitres,
    view::Step as Shown,
};

/// Water that rinses the filter.
pub const VOLUME: Millilitres = Millilitres::new(500);
/// Time in ms in which the pressure falls.
const VENTING: u32 = 1_500;
/// Pause in ms at the end.
const PAUSE: u32 = 1_000;

/// Step of the activation.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Filter {
    /// Pause with closed valves.
    Rest,
    /// Let the pressure out.
    Vent,
    /// Pump cold water through the filter.
    Wash,
}

impl Filter {
    /// Get what follows the step.
    pub const fn next(self) -> Next<Self> {
        match self {
            Self::Rest => Next::Done,
            Self::Vent => Next::Go(Self::Rest),
            Self::Wash => Next::Go(Self::Vent),
        }
    }

    /// Get the demand of the step.
    pub const fn phase(self) -> Phase {
        match self {
            Self::Rest => Phase::wait(PAUSE),
            Self::Vent => Phase::wait(VENTING).with_valves(OUTLET_PATH),
            Self::Wash => Phase::pump(Pattern::Filter, Amount::Volume(VOLUME)).with_valves(OUTLET_PATH),
        }
    }

    /// Get what the step does for the state.
    pub const fn shown(self) -> Shown { if matches!(self, Self::Wash) { Shown::Rinse } else { Shown::Finish } }
}
