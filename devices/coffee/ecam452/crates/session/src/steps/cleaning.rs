//! Cleaning of the milk circuit with hot water.

use crate::phase::{Next, OUTLET_PATH, Phase};
use ecam_model::{
    demand::{Amount, Heat, Pattern},
    thermistor::Reading,
    units::Temperature,
    view::Step as Shown,
};

/// Temperature of the water, and of the boiler during the question.
const TARGET: Reading = Reading::at(Temperature::from_degrees(90));
/// Reading above 70 °C from which the water flows.
const START: Reading = Reading::new(376);
/// Duration of the cleaning in ms.
const DURATION: u32 = 8_500;
/// Pause in ms at the end.
const RESTING: u32 = 2_000;

/// Step of the cleaning.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cleaning {
    /// Wait for the confirmation of the user.
    Ask,
    /// Pause with closed valves.
    Rest,
    /// Heat the water.
    Warm,
    /// Pump hot water through the milk container.
    Wash,
}

impl Cleaning {
    /// Get what follows the step.
    pub const fn next(self) -> Next<Self> {
        Next::Go(match self {
            Self::Ask => Self::Warm,
            Self::Rest => return Next::Done,
            Self::Warm => Self::Wash,
            Self::Wash => Self::Rest,
        })
    }

    /// Get the share of the water in percent that has flowed after `age` ms of
    /// the step.
    pub fn percent(self, age: u32) -> u8 {
        match self {
            Self::Ask | Self::Warm => 0,
            Self::Rest => 100,
            // nonzero: a constant.
            Self::Wash => age.saturating_mul(100).wrapping_div(DURATION).min(100).saturating_cast(),
        }
    }

    /// Get the demand of the step.
    pub const fn phase(self) -> Phase {
        match self {
            Self::Ask => Phase::ASK.with_heat(Heat::Hold(TARGET)),
            Self::Rest => Phase::wait(RESTING),
            Self::Warm => Phase::preheat(START, 0).with_heat(Heat::Hold(TARGET)).with_valves(OUTLET_PATH),
            Self::Wash => Phase::pump(Pattern::Clean, Amount::Time(DURATION))
                .with_heat(Heat::Flow(TARGET))
                .with_valves(OUTLET_PATH),
        }
    }

    /// Get what the step does for the state.
    pub const fn shown(self) -> Shown {
        match self {
            Self::Ask => Shown::Wait,
            Self::Rest => Shown::Finish,
            Self::Warm => Shown::Heat,
            Self::Wash => Shown::Rinse,
        }
    }
}
