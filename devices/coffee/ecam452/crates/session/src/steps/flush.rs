//! Water through the empty brew unit: rinses and the water of a long coffee.

use crate::{
    phase::{Abort, BREW_PATH, CLOSED, Codes, Next, Phase, Until},
    steps::{
        Context,
        NEGLIGIBLE,
        empty::{EMPTY, JAMMED},
        refill,
        water::EXTRA,
    },
};
use ecam_model::{
    demand::{Amount, Heat, Pattern, Stroke, Valves},
    thermistor::Reading,
    units::{Millilitres, Temperature},
};

/// Longest wait for the boiler in ms when the machine is switched on or off.
const HEATING: u32 = 60_000;
/// Time in ms with open valve before the pump starts.
const OPENING: u32 = 500;
/// Time in ms in which the pressure falls.
const DRIPPING: u32 = 3_000;
/// The same after a rinse on demand, and its pause at the end.
const RINSE_DRIPPING: u32 = 1_000;
/// Shortest time in ms from the first water after switching on to its end.
const START_PUMPING: u32 = 5_000;
/// Water in ml after switching on that finds the valve closed.
const START_CLOSED: u16 = 2;
/// Reading above 80 °C for the first water of a rinse.
const RINSE_START: Reading = Reading::new(458);
/// The same after switching on, and before switching off with a boiler that has
/// cooled down, 50 °C.
const EARLY_START: Reading = Reading::new(224);
/// Temperature below which the boiler heats up before the rinse that switches
/// off. The boiler of a machine that saves energy is 10 K warmer.
const COOLED: Reading = Reading::at(Temperature::from_degrees(40));
/// Temperature of the boiler that is switched on.
const START: Reading = Reading::at(Temperature::from_degrees(130));
/// Temperature of a rinse.
const RINSE: Reading = Reading::at(Temperature::from_degrees(95));
/// Temperature of water for a cup.
const CUP: Reading = Reading::at(Temperature::from_degrees(96));
/// Temperature of water for a cup with the lower table of temperatures.
const MILD_CUP: Reading = Reading::at(Temperature::from_degrees(75));

/// Purpose of the water.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Purpose {
    /// Water of a long coffee.
    Dilution,
    /// Rinse before a beverage.
    PreRinse,
    /// Rinse on demand.
    Rinse,
    /// Rinse before the machine turns off.
    SwitchOff,
    /// Rinse after switching on.
    SwitchOn,
}

/// Movements of the brew unit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Attempt {
    /// First.
    First,
    /// Second, after coffee was found in the brew unit.
    Second,
}

/// Position in the program.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Position {
    /// Wait until the user has placed an empty cup.
    Ask,
    /// Wait until the user has refilled the tank and emptied the grounds
    /// container.
    Drawer,
    /// Let the pressure fall.
    Drip,
    /// Pump more water.
    Extra,
    /// Move the brew unit home.
    Home(Attempt),
    /// Open the valve and wait for the boiler.
    Open,
    /// Press the empty brew unit.
    Press(Attempt),
    /// Pump.
    Pump,
    /// Wait until the user has taken the cup away.
    Remove,
    /// Pause at the end.
    Rest,
    /// Move the brew unit to where it stays.
    Return,
}

/// Water through the brew unit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Flush {
    /// Purpose.
    pub purpose: Purpose,
    /// Position in the program.
    pub step:    Position,
}

impl Flush {
    /// Get the numbers of the step.
    pub const fn codes(self) -> Codes {
        let (sub, usual) = match self.purpose {
            Purpose::Dilution => match self.step {
                Position::Ask | Position::Drawer | Position::Home(_) => (2, Codes::PREPARING),
                Position::Press(_) => (3, Codes::PREPARING),
                Position::Open => (4, Codes::PREPARING),
                Position::Extra | Position::Pump => (7, 0x0B),
                Position::Drip => (8, Codes::FINISHING),
                Position::Return | Position::Remove | Position::Rest => (9, Codes::FINISHING),
            },
            Purpose::PreRinse => match self.step {
                Position::Ask | Position::Drawer => (15, 5),
                Position::Home(_) => (2, 0x0D),
                Position::Press(_) => (3, 0x0D),
                Position::Open => (4, 0x0D),
                Position::Extra | Position::Pump => (7, 0x0D),
                Position::Drip => (8, 0x0D),
                Position::Return | Position::Rest => (9, 0x0D),
                Position::Remove => (16, 7),
            },
            Purpose::Rinse => match self.step {
                Position::Ask | Position::Drawer | Position::Home(_) => (1, 0x0A),
                Position::Press(_) => (2, 0x0A),
                Position::Open => (3, 0x0A),
                Position::Extra | Position::Pump => (4, 0x0A),
                Position::Drip => (5, 0x0A),
                Position::Return | Position::Remove => (8, 0x0A),
                Position::Rest => (14, Codes::FINISHING),
            },
            Purpose::SwitchOff => match self.step {
                Position::Ask | Position::Drawer | Position::Home(_) => (3, 0x0A),
                Position::Press(_) => (4, 0x0A),
                Position::Open => (5, 0x0A),
                Position::Extra | Position::Pump | Position::Drip => (6, 0x0B),
                Position::Return | Position::Remove | Position::Rest => (7, 0x0A),
            },
            Purpose::SwitchOn => match self.step {
                Position::Drawer => (0, 0),
                Position::Ask | Position::Home(_) => (1, 0x0A),
                Position::Press(_) | Position::Open => (2, 0x0A),
                Position::Extra | Position::Pump => (5, 0x0B),
                Position::Drip | Position::Return | Position::Remove | Position::Rest => (6, Codes::FINISHING),
            },
        };
        Codes::new(usual, sub)
    }

    /// Whether the water does not pass the boiler valve.
    fn is_cold(self, seen: &Context) -> bool {
        matches!(self.purpose, Purpose::Dilution | Purpose::PreRinse) && seen.beverage.is_cold()
    }

    /// Whether the part has nothing left that the user could end.
    pub const fn is_late(self) -> bool {
        let Self { purpose, step } = self;
        match purpose {
            Purpose::Dilution | Purpose::PreRinse => matches!(step, Position::Drip | Position::Return),
            Purpose::Rinse => matches!(step, Position::Rest),
            Purpose::SwitchOff | Purpose::SwitchOn => false,
        }
    }

    /// Whether the water is left out when the tank or the grounds container is
    /// taken out: the machine then only moves the brew unit to where it stays.
    pub const fn is_parting(self) -> bool {
        matches!(
            self,
            Self { purpose: Purpose::SwitchOff | Purpose::SwitchOn, step: Position::Pump }
                | Self { purpose: Purpose::SwitchOff, step: Position::Open }
        )
    }

    /// Whether the step waits for the refill of an empty tank: the water of a
    /// long coffee.
    pub fn needs_refill(self, seen: &Context) -> bool {
        matches!(self, Self { purpose: Purpose::Dilution, step: Position::Pump })
            && self.volume(seen).saturating_sub(seen.pumped) > NEGLIGIBLE
    }

    /// Get the first step for `purpose`.
    pub const fn new(purpose: Purpose) -> Self {
        let step = match purpose {
            Purpose::PreRinse => Position::Ask,
            Purpose::Dilution | Purpose::Rinse | Purpose::SwitchOff | Purpose::SwitchOn => {
                Position::Home(Attempt::First)
            },
        };
        Self { purpose, step }
    }

    /// Get what follows the step.
    pub const fn next(self, seen: &Context) -> Next<Self> {
        let purpose = self.purpose;
        let step = match self.step {
            Position::Drawer | Position::Remove | Position::Rest => return Next::Done,
            // The brew unit is home before a beverage.
            Position::Ask => Position::Press(Attempt::First),
            // Nothing has to be measured, and nothing rinsed.
            Position::Home(_) if matches!(purpose, Purpose::SwitchOn) && !seen.is_rinse_due && !seen.needs_stroke => {
                return Next::Done;
            },
            Position::Home(attempt) => Position::Press(attempt),
            Position::Press(attempt) => match (seen.thickness, purpose) {
                // The rinse follows once the brew unit is empty.
                (Some(EMPTY..JAMMED), Purpose::SwitchOn) if seen.is_rinse_due && matches!(attempt, Attempt::First) => {
                    Position::Home(Attempt::Second)
                },
                // The machine starts and stops also with coffee in the brew
                // unit.
                (Some(EMPTY..), Purpose::SwitchOff | Purpose::SwitchOn) => Position::Return,
                (_, Purpose::SwitchOff) if seen.is_brewed && !seen.is_water_low => {
                    if has_cooled(seen) {
                        Position::Open
                    } else {
                        Position::Pump
                    }
                },
                (_, Purpose::SwitchOn) if seen.is_rinse_due => Position::Open,
                (_, Purpose::SwitchOff | Purpose::SwitchOn) => Position::Return,
                (Some(EMPTY..JAMMED), _) if matches!(attempt, Attempt::First) => Position::Home(Attempt::Second),
                (Some(JAMMED..), _) => return Next::Abort(Abort::Blocked),
                _ => Position::Open,
            },
            Position::Open if matches!(purpose, Purpose::SwitchOn) && !seen.has_rinse => Position::Return,
            Position::Open => Position::Pump,
            Position::Extra => Position::Drip,
            Position::Pump => match purpose {
                Purpose::SwitchOff | Purpose::SwitchOn => Position::Return,
                Purpose::Dilution | Purpose::PreRinse | Purpose::Rinse => Position::Drip,
            },
            Position::Drip => Position::Return,
            Position::Return => match purpose {
                Purpose::PreRinse => Position::Remove,
                Purpose::Rinse => Position::Rest,
                Purpose::Dilution | Purpose::SwitchOff | Purpose::SwitchOn => return Next::Done,
            },
        };
        Next::Go(Self { purpose, step })
    }

    /// Get the progress in percent.
    pub fn percent(self, seen: &Context) -> u8 {
        match self.step {
            Position::Ask | Position::Drawer | Position::Home(_) | Position::Press(_) | Position::Open => 0,
            Position::Rest => 100,
            _ if matches!(self.purpose, Purpose::Rinse | Purpose::SwitchOff) => 0,
            Position::Pump => {
                let whole =
                    if self.purpose == Purpose::SwitchOn { self.volume(seen) } else { seen.beverage.recipe.water };
                let share = u32::from(seen.pumped.get()).saturating_mul(100).checked_div(whole.get().into());
                share.map_or(0, |percent| percent.min(100).saturating_cast())
            },
            Position::Drip | Position::Extra | Position::Return | Position::Remove => 100,
        }
    }

    /// Get the demand of the step.
    pub fn phase(self, seen: &Context) -> Phase {
        let valves: Valves = if self.is_cold(seen) { CLOSED } else { BREW_PATH };
        let target = self.target(seen);
        let is_unheated = matches!(self.purpose, Purpose::PreRinse);
        let still = target.filter(|_| !is_unheated).map_or(Heat::Off, Heat::HeatUp);
        let hold = target.map_or(Heat::Off, Heat::Hold);
        let is_start = self.purpose == Purpose::SwitchOn;
        match self.step {
            Position::Ask | Position::Drawer => Phase::ASK,
            Position::Remove => Phase::ASK.with_heat(hold),
            Position::Home(_) => Phase::moving(Stroke::Home).with_heat(still),
            Position::Press(_) => {
                let stroke = match self.purpose {
                    Purpose::Rinse | Purpose::SwitchOff | Purpose::SwitchOn => Stroke::Measure,
                    Purpose::Dilution | Purpose::PreRinse => Stroke::Press,
                };
                Phase::moving(stroke).with_heat(still)
            },
            Position::Open => match (self.purpose, target) {
                (Purpose::Rinse, _) => Phase::preheat(RINSE_START, OPENING).with_heat(still).with_valves(valves),
                (Purpose::SwitchOn, _) => {
                    // The time counts from the movement on.
                    Phase::preheat(EARLY_START, 0).with_limit(HEATING.saturating_sub(seen.waited)).with_heat(still)
                },
                (Purpose::Dilution, Some(reading)) => Phase::warm(reading, OPENING).with_valves(valves),
                (Purpose::SwitchOff, _) => Phase::preheat(EARLY_START, OPENING)
                    .with_limit(HEATING)
                    .with_heat(Heat::HeatUp(RINSE))
                    .with_valves(valves),
                (Purpose::Dilution | Purpose::PreRinse, _) => Phase::wait(OPENING).with_valves(valves),
            },
            Position::Extra | Position::Pump => {
                let pattern = match self.purpose {
                    Purpose::Dilution | Purpose::PreRinse if self.is_cold(seen) => Pattern::ColdRinse,
                    Purpose::SwitchOff => Pattern::Full,
                    Purpose::SwitchOn => Pattern::Fill,
                    Purpose::Dilution | Purpose::PreRinse | Purpose::Rinse => Pattern::Rinse,
                };
                let phase = Phase::pump(pattern, Amount::Volume(self.volume(seen)));
                if is_start {
                    let is_open = seen.pumped.get() >= START_CLOSED;
                    let open = if is_open { valves } else { CLOSED };
                    return Phase { until: Until::PumpedAfter(START_PUMPING), ..phase }
                        .with_heat(if is_open { Heat::Flow(RINSE) } else { still })
                        .with_valves(open);
                }
                phase.with_heat(target.map_or(Heat::Off, Heat::Flow)).with_valves(valves)
            },
            Position::Drip if self.purpose == Purpose::Rinse => {
                Phase::wait(RINSE_DRIPPING).with_heat(hold).with_valves(valves)
            },
            Position::Drip => Phase::wait(DRIPPING).with_heat(hold).with_valves(valves),
            Position::Rest => Phase::wait(RINSE_DRIPPING).with_heat(hold),
            Position::Return => match self.purpose {
                Purpose::SwitchOff => Phase::moving(Stroke::Park),
                Purpose::SwitchOn => Phase::moving(Stroke::Home),
                Purpose::Rinse => Phase::moving(Stroke::Home).with_heat(hold),
                Purpose::Dilution | Purpose::PreRinse => {
                    Phase::moving(Stroke::Home).with_heat(hold).with_valves(valves)
                },
            },
        }
    }

    /// Get the temperature, `None` for a boiler that stays off or only heats up
    /// before the water.
    pub fn target(self, seen: &Context) -> Option<Reading> {
        match self.purpose {
            Purpose::SwitchOff => None,
            Purpose::Dilution | Purpose::PreRinse if self.is_cold(seen) => None,
            Purpose::Dilution | Purpose::PreRinse => Some(if seen.beverage.recipe.is_fixed { MILD_CUP } else { CUP }),
            Purpose::Rinse => Some(RINSE),
            Purpose::SwitchOn => seen.is_rinse_due.then_some(START),
        }
    }

    /// Get the volume.
    fn volume(self, seen: &Context) -> Millilitres {
        if self.step == Position::Extra {
            return EXTRA;
        }
        let volume = match self.purpose {
            Purpose::Dilution => seen.beverage.recipe.water,
            Purpose::PreRinse if self.is_cold(seen) => Millilitres::new(40),
            Purpose::PreRinse => Millilitres::new(50),
            Purpose::Rinse => Millilitres::new(70),
            Purpose::SwitchOff => Millilitres::new(25),
            Purpose::SwitchOn if seen.is_first_rinse => return Millilitres::new(100),
            Purpose::SwitchOn => Millilitres::new(71),
        };
        volume.saturating_add(refill(seen.evaporation))
    }
}

/// Whether the rest of the heat is too little for the rinse that switches off.
/// A boiler without a reading cannot heat.
const fn has_cooled(seen: &Context) -> bool { matches!(seen.boiler, Some(shown) if shown.get() < COOLED.get()) }
