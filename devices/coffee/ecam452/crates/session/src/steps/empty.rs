//! Emptying of the water circuit for transport or frost.

use crate::{
    phase::{Abort, BREW_PATH, Codes, Next, OUTLET_PATH, Phase, SPOUT_PATH},
    steps::{Context, flush::Attempt},
};
use ecam_model::{
    demand::{Amount, Heat, Pattern, Stroke, Valves},
    thermistor::Reading,
    units::{Millilitres, Temperature},
};

/// Thickness in encoder edges from which the brew unit is not empty.
pub const EMPTY: u16 = 10;
/// Thickness in encoder edges that a second movement does not eject.
pub const JAMMED: u16 = 90;
/// Water that shows that the pump works.
const FIRST: Millilitres = Millilitres::new(50);
/// Longest time in ms for the first water.
const FIRST_TIME: u32 = 40_000;
/// Time in ms in which the pump blows through the brew unit.
const BLOWING: u32 = 10_000;
/// Time in ms in which the pump blows through the spout alone.
const SPOUTING: u32 = 2_000;
/// Time in ms in which the pressure falls.
const VENTING: u32 = 500;
/// Temperature of the boiler that dries.
const DRYING: Reading = Reading::at(Temperature::from_degrees(110));
/// Reading above 95 °C from which the time for drying counts.
const DRY: Reading = Reading::new(577);
/// Time in ms in which the hot boiler dries.
const DRYING_TIME: u32 = 10_000;

/// Step of the emptying.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Empty {
    /// Wait until the user has emptied the tank.
    Ask,
    /// Blow the water through the brew unit.
    Blow,
    /// Blow the water through the parked brew unit.
    BlowAgain,
    /// Blow the water through both ways.
    BlowBoth,
    /// Blow the water through the spout.
    BlowSpout,
    /// Keep the boiler hot with open valves.
    Dry,
    /// Everything is done. The user confirms.
    Finish,
    /// Pump the first water.
    First,
    /// Heat the empty boiler with open valves.
    Heat,
    /// Move the brew unit home.
    Home(Attempt),
    /// Wait until the EEPROM knows that the water leaves the machine.
    Mark,
    /// Move the brew unit to where it stays.
    Park,
    /// Press the empty brew unit.
    Press(Attempt),
    /// Wait until the EEPROM has all changes.
    Store,
    /// Let the pressure out.
    Vent,
}

impl Empty {
    /// First step.
    pub const START: Self = Self::Home(Attempt::First);

    /// Get the numbers of the step.
    pub const fn codes(self) -> Codes {
        match self {
            Self::Ask => Codes::new(Codes::WAITING, 6),
            Self::Blow | Self::Mark => Codes::new(0x0B, 7),
            Self::BlowAgain => Codes::new(0x0B, 10),
            Self::BlowBoth | Self::BlowSpout => Codes::new(0x0B, 11),
            Self::Dry => Codes::new(0x0B, 15),
            Self::Finish => Codes::new(4, 6),
            Self::First => Codes::new(0x0A, 5),
            Self::Heat => Codes::new(0x0B, 13),
            Self::Home(_) => Codes::new(0x0A, 3),
            Self::Park | Self::Vent => Codes::new(0x0B, 8),
            Self::Press(_) => Codes::new(0x0A, 4),
            Self::Store => Codes::new(0x0B, 17),
        }
    }

    /// Whether the user has done what the step waits for. A pump that blows
    /// needs an empty tank, also after a pause.
    pub const fn is_prepared(self, seen: &Context) -> bool {
        match self {
            Self::Ask | Self::Blow | Self::BlowAgain | Self::BlowBoth | Self::BlowSpout | Self::Mark => {
                seen.is_water_low
            },
            Self::Dry
            | Self::Finish
            | Self::First
            | Self::Heat
            | Self::Home(_)
            | Self::Park
            | Self::Press(_)
            | Self::Store
            | Self::Vent => true,
        }
    }

    /// Whether the spout has to be at the outlet.
    pub const fn needs_spout(self) -> bool { !matches!(self, Self::Ask | Self::Finish) }

    /// Get what follows the step.
    pub const fn next(self, seen: &Context) -> Next<Self> {
        Next::Go(match self {
            Self::Ask => Self::Mark,
            Self::Mark => Self::Blow,
            Self::Blow => Self::Vent,
            Self::BlowAgain => Self::BlowSpout,
            Self::BlowBoth => Self::Heat,
            Self::BlowSpout => Self::BlowBoth,
            Self::Dry => Self::Store,
            Self::Finish => return Next::Done,
            Self::First => Self::Ask,
            Self::Heat => Self::Dry,
            Self::Home(attempt) => Self::Press(attempt),
            Self::Park => Self::BlowAgain,
            Self::Press(attempt) => match (seen.thickness, attempt) {
                (Some(JAMMED..), _) => return Next::Abort(Abort::Blocked),
                (Some(EMPTY..), Attempt::First) => Self::Home(Attempt::Second),
                _ => Self::First,
            },
            Self::Store => Self::Finish,
            Self::Vent => Self::Park,
        })
    }

    /// Get the demand of the step.
    pub fn phase(self) -> Phase {
        let blow = |time, valves: Valves| Phase::pump(Pattern::Drain, Amount::Time(time)).with_valves(valves);
        match self {
            Self::Ask | Self::Finish => Phase::ASK,
            Self::Blow | Self::BlowAgain => blow(BLOWING, BREW_PATH),
            Self::BlowBoth => blow(BLOWING, OUTLET_PATH),
            Self::BlowSpout => blow(SPOUTING, SPOUT_PATH),
            Self::Dry => Phase::wait(DRYING_TIME).with_heat(Heat::HeatUp(DRYING)).with_valves(OUTLET_PATH),
            Self::First => {
                Phase::pump(Pattern::Drain, Amount::Volume(FIRST)).with_limit(FIRST_TIME).with_valves(BREW_PATH)
            },
            Self::Heat => Phase::preheat(DRY, 0).with_heat(Heat::HeatUp(DRYING)).with_valves(OUTLET_PATH),
            Self::Home(_) => Phase::moving(Stroke::Home),
            Self::Park => Phase::moving(Stroke::Park),
            Self::Press(_) => Phase::moving(Stroke::Press),
            Self::Mark | Self::Store => Phase::STORE,
            Self::Vent => Phase::wait(VENTING).with_valves(BREW_PATH),
        }
    }
}
