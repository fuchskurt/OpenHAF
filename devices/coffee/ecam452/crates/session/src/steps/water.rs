//! Hot water from the spout.

use crate::{
    beverage::Beverage,
    phase::{BREW_PATH, Codes, Next, OUTLET_PATH, Phase, Until},
    steps::{Context, cooling_goal, refill},
};
use ecam_model::{
    demand::{Amount, Heat, Pattern, Water},
    thermistor::Reading,
    units::{Millilitres, Temperature},
};

/// Code of the tea water.
const TEA: u8 = 0x2B;
/// Most water in ml that cools the boiler after steam.
const COOLING: Millilitres = Millilitres::new(50);
/// Thirty-seconds of the heat above the limit that the cooling water leaves.
/// The sensor follows the boiler late.
const LEFT: u16 = 26;
/// Time in ms before the cooling water, and after it with an open valve.
const SETTLING: u32 = 100;
/// Time in ms in which the pressure falls.
const DRIPPING: u32 = 3_000;
/// Pause in ms at the end.
const PAUSE: u32 = 2_000;
/// More water on demand.
pub const EXTRA: Millilitres = Millilitres::new(185);
/// Temperature of the boiler while the pressure falls.
const HOLDING: Reading = Reading::at(Temperature::from_degrees(95));

/// Step of the hot water.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pour {
    /// Cool the boiler with water through the brew unit.
    Cool(Reading),
    /// Wait before the cooling water, which flows down to this reading.
    Delay(Reading),
    /// Let the pressure fall.
    Drip,
    /// Pump more water.
    Extra,
    /// Pump.
    Pump,
    /// Pause with closed valves.
    Rest,
    /// Let the pressure of the cooling water fall.
    Settle,
    /// Heat the boiler.
    Warm,
}

impl Pour {
    /// Get the numbers of the step.
    pub const fn codes(self) -> Codes {
        match self {
            Self::Cool(_) | Self::Delay(_) | Self::Settle | Self::Warm => Codes::new(Codes::PREPARING, 2),
            Self::Extra | Self::Pump => Codes::new(0x0B, 3),
            Self::Drip | Self::Rest => Codes::new(Codes::FINISHING, 6),
        }
    }

    /// Get what follows the step.
    pub fn next(self, seen: &Context) -> Next<Self> {
        Next::Go(match self {
            // Steam would come out of the open spout.
            Self::Warm => cooling_goal(seen, LEFT).map_or(Self::Pump, Self::Delay),
            Self::Delay(goal) => Self::Cool(goal),
            Self::Cool(_) => Self::Settle,
            Self::Settle => Self::Pump,
            Self::Extra | Self::Pump => Self::Drip,
            Self::Drip => Self::Rest,
            Self::Rest => return Next::Done,
        })
    }

    /// Get the progress in percent after `pumped`.
    pub fn percent(self, volume: Millilitres, pumped: Millilitres) -> u8 {
        match self {
            Self::Cool(_) | Self::Delay(_) | Self::Settle | Self::Warm => 0,
            Self::Pump => {
                let share = u32::from(pumped.get()).saturating_mul(100).checked_div(volume.get().into());
                share.map_or(100, |percent| percent.min(100).saturating_cast())
            },
            Self::Drip | Self::Extra | Self::Rest => 100,
        }
    }

    /// Get the demand of the step.
    pub const fn phase(self, seen: &Context) -> Phase {
        let beverage = &seen.beverage;
        let target = target(beverage);
        let pour = Phase::pump(pattern(beverage), Amount::Volume(EXTRA))
            .with_heat(Heat::Flow(target))
            .with_valves(OUTLET_PATH);
        match self {
            Self::Cool(goal) => {
                let phase = Phase::pump(Pattern::Chill, Amount::Volume(COOLING)).with_valves(BREW_PATH);
                Phase { until: Until::Below(goal), ..phase }
            },
            Self::Delay(_) => Phase::wait(SETTLING),
            Self::Settle => Phase::wait(SETTLING).with_valves(BREW_PATH),
            Self::Warm => Phase::warm(target, 0),
            Self::Extra => pour,
            Self::Pump => {
                let amount = Amount::Volume(beverage.recipe.water.saturating_add(refill(seen.evaporation)));
                pour.with_water(Some(Water { amount, pattern: pattern(beverage) }))
            },
            Self::Drip => Phase::wait(DRIPPING).with_heat(Heat::Hold(HOLDING)).with_valves(OUTLET_PATH),
            Self::Rest => Phase::wait(PAUSE),
        }
    }
}

/// Get the rhythm of the pump.
const fn pattern(beverage: &Beverage) -> Pattern {
    match (beverage.code, beverage.recipe.tea) {
        (TEA, 0 | 1) => Pattern::Tea,
        (TEA, 3..) => Pattern::WeakTea,
        _ => Pattern::Water,
    }
}

/// Get the temperature of the water.
const fn target(beverage: &Beverage) -> Reading {
    Reading::at(Temperature::from_degrees(match (beverage.code, beverage.recipe.tea) {
        (TEA, 0) => 78,
        (TEA, 1) => 86,
        (TEA, 2) => 91,
        _ => 96,
    }))
}
