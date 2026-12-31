//! Early end of a part: the pressure falls, then the brew unit goes home.

use crate::phase::{BREW_PATH, Codes, Next, Phase};
use ecam_model::{
    demand::{Amount, Pattern, Stroke, Valves},
    thermistor::Reading,
    units::Millilitres,
};

/// Time in ms in which the pressure of wet coffee falls.
pub const DRIPPING: u32 = 3_000;
/// Time in ms before dry coffee is pressed, and the pause after water.
pub const PAUSE: u32 = 2_000;
/// Time in ms with open valves after steam.
const VENTING: u32 = 1_250;
/// Pause in ms after steam that had a way out.
const VENTED: u32 = 2_500;
/// Pause in ms after steam without an accessory.
pub const UNVENTED: u32 = 3_500;
/// Pause in ms after hot water that a missing tank or grounds container has
/// ended, from their return on.
pub const REFITTED: u32 = 500;
/// Thickness in encoder edges for a millilitre that wets dry coffee.
const EDGES: u16 = 8;
/// Thickness in encoder edges of too much coffee, which gets no water.
const TOO_THICK: u16 = 91;
/// Reading at 116 °C, from which dry coffee gets no water.
const TOO_HOT: Reading = Reading::new(718);

/// What follows a pause with closed valves.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Then {
    /// The end.
    Done,
    /// The brew unit goes home.
    Eject,
    /// Dry coffee is pressed and wet so that it falls out.
    Press,
}

/// Step of the end.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum End {
    /// Let the pressure of the wet coffee fall.
    Drip,
    /// Eject the coffee.
    Eject,
    /// Press the dry coffee.
    Press,
    /// Pause in ms with all loads off.
    Rest(u32, Then),
    /// Keep the valves of the ended steam open.
    Vent(Valves),
    /// Wet the dry coffee.
    Wet(Millilitres),
}

impl End {
    /// Numbers of the steps for a coffee.
    pub const CODES: Codes = Codes::new(Codes::ENDED, 16);

    /// Get what follows the step for coffee of `thickness` and a boiler with
    /// `reading`.
    pub fn next(self, thickness: Option<u16>, reading: Option<Reading>) -> Next<Self> {
        match self {
            Self::Drip | Self::Rest(_, Then::Eject) => Next::Go(Self::Eject),
            Self::Eject | Self::Rest(_, Then::Done) => Next::Done,
            Self::Press => match thickness {
                Some(edges @ EDGES..TOO_THICK) if reading.is_some_and(|shown| shown < TOO_HOT) => {
                    // nonzero: a constant.
                    Next::Go(Self::Wet(Millilitres::new(edges.wrapping_div(EDGES))))
                },
                _ => Next::Go(Self::Eject),
            },
            Self::Rest(_, Then::Press) => Next::Go(Self::Press),
            Self::Vent(_) => Next::Go(Self::Rest(VENTED, Then::Done)),
            Self::Wet(_) => Next::Go(Self::Drip),
        }
    }

    /// Whether the step opens the outlet.
    pub const fn opens_outlet(self) -> bool { matches!(self, Self::Vent(valves) if valves.outlet) }

    /// Get the demand of the step.
    pub const fn phase(self) -> Phase {
        match self {
            Self::Drip => Phase::wait(DRIPPING).with_valves(BREW_PATH),
            Self::Eject => Phase::moving(Stroke::Home),
            Self::Press => Phase::moving(Stroke::Press),
            Self::Rest(time, _) => Phase::wait(time),
            Self::Vent(valves) => Phase::wait(VENTING).with_valves(valves),
            Self::Wet(volume) => Phase::pump(Pattern::Full, Amount::Volume(volume)).with_valves(BREW_PATH),
        }
    }
}
