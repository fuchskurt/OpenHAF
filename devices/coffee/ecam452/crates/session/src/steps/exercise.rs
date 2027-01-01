//! Removal of the brew unit for cleaning.

use crate::phase::{Next, Phase};
use ecam_model::{demand::Stroke, view::Step as Shown};

/// Step of the removal.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Exercise {
    /// Wait until the user has cleaned and fitted the brew unit.
    Ask,
    /// Move the brew unit home.
    Home,
    /// Move the brew unit to where it can be taken out.
    Park,
    /// Press the empty brew unit, which measures its stroke.
    Press,
}

impl Exercise {
    /// Get what follows the step.
    pub const fn next(self) -> Next<Self> {
        match self {
            Self::Ask => Next::Done,
            Self::Home => Next::Go(Self::Press),
            Self::Park => Next::Go(Self::Ask),
            Self::Press => Next::Go(Self::Park),
        }
    }

    /// Get the demand of the step.
    pub const fn phase(self) -> Phase {
        match self {
            Self::Ask => Phase::ASK,
            Self::Home => Phase::moving(Stroke::Home),
            Self::Park => Phase::moving(Stroke::Park),
            Self::Press => Phase::moving(Stroke::Measure),
        }
    }

    /// Get what the step does for the state.
    pub const fn shown(self) -> Shown { if matches!(self, Self::Ask) { Shown::Wait } else { Shown::Move } }
}
