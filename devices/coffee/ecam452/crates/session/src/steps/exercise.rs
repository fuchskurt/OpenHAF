//! Removal of the brew unit for cleaning.

use crate::phase::{Codes, Next, Phase};
use ecam_model::demand::Stroke;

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
    /// Get the numbers of the step.
    pub const fn codes(self) -> Codes {
        match self {
            Self::Ask => Codes::new(Codes::WAITING, 10),
            Self::Home => Codes::new(0x0A, 3),
            Self::Park => Codes::new(0x0A, 6),
            Self::Press => Codes::new(0x0A, 4),
        }
    }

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
}
