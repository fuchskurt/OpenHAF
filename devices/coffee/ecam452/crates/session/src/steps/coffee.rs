//! One brewing: grind, press, infuse, brew and eject.

use crate::{
    beverage::{Brewing, DOSE_PER_EDGE, held},
    phase::{Abort, BREW_PATH, CLOSED, Codes, Next, Phase},
    steps::{Context, NEGLIGIBLE, milk, water::EXTRA},
};
use ecam_model::{
    demand::{Amount, Grind, Heat, Pattern, Stroke, Valves, Water},
    observation::Accessory,
    report::Evaporation,
    thermistor::Reading,
    units::{Millilitres, Temperature},
    view::Warmth,
};

/// Pause in ms between grinder and brew unit.
const AFTER_GRINDING: u32 = 250;
/// Shortest pause in ms with pressed coffee.
const DWELL: u32 = 1_000;
/// Pause in ms with a hot boiler before the first water.
const LEAD: u32 = 500;
/// Pause in ms after the pre-infusion before the coffee is pressed again.
const AFTER_INFUSION: u32 = 500;
/// Time in ms from the pre-infusion to the main water.
const STEEPING: u32 = 2_000;
/// Time in ms in which the pressure falls and water leaves the coffee.
const DRIPPING: u32 = 5_000;
/// Water in ml that the boiler heats without power at the end.
const LAST_WATER: Millilitres = Millilitres::new(10);
/// Water in ml of [`Coffee::Extra`] after which the boiler gets no power.
const EXTRA_HEATED: Millilitres = Millilitres::new(180);
/// Pre-infusion.
const INFUSION: Millilitres = Millilitres::new(12);
/// Pre-infusion with the slow pump.
const SLOW_INFUSION: Millilitres = Millilitres::new(8);
/// Thickness in encoder edges of too little coffee.
const TOO_THIN: u16 = 10;
/// Thickness in encoder edges of too much coffee.
const TOO_THICK: u16 = 91;
/// Distance in encoder edges to the empty stroke from which the brew unit is
/// closed.
const CLOSING: u16 = 90;
/// Amount in ml from which the water is less hot.
const LARGE: u16 = 81;
/// Water that has evaporated from the boiler.
const MISSING: Millilitres = Millilitres::new(11);
/// Water that replaces the steam in boiler and pipes before a coffee.
pub const STEAM_REFILL: Millilitres = Millilitres::new(14);
/// Rise of the target in counts of the sensor after the cooling water.
const REHEATING: u16 = 44;
/// Cooling water from which the boiler is full again.
const COOLED: Millilitres = Millilitres::new(7);
/// Water that passes the coffee before a low flow means too fine coffee.
const WETTING: Millilitres = Millilitres::new(6);
/// Correction for large amounts in counts of the sensor.
const LARGE_OFFSET: u16 = 41;

/// Lowest reading of a machine that is hot when it is switched on.
const HOT_AT_START: u16 = 458;
/// Lowest reading of a machine that is warm when it is switched on.
const WARM_AT_START: u16 = 164;

/// Temperatures in degrees while the brew unit is prepared, for each setting
/// from a hot to a cold machine.
const PREPARING: Table = Table { fixed: [90, 95, 99], rows: [[90, 95, 99], [95, 99, 100], [99, 100, 100]] };
/// Temperatures in degrees for the first water.
const INFUSING: Table = Table { fixed: [94, 103, 111], rows: [[97, 105, 108], [101, 108, 113], [106, 114, 119]] };
/// Temperatures in degrees for the main water.
const BREWING: Table = Table { fixed: [89, 97, 99], rows: [[92, 99, 96], [97, 103, 103], [102, 110, 106]] };

/// Temperatures in degrees, each from a hot to a cold machine.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Table {
    /// For recipes with temperatures of their own.
    fixed: [u8; 3],
    /// For each setting.
    rows:  [[u8; 3]; 3],
}

/// Temperature setting of the coffee.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Strength {
    /// High.
    High,
    /// Low.
    Low,
    /// Medium.
    Medium,
}

impl Strength {
    /// Create from the number of the settings.
    pub const fn new(setting: u8) -> Self {
        match setting {
            0 => Self::Low,
            1 => Self::Medium,
            _ => Self::High,
        }
    }

    /// Get the row of a table of temperatures.
    const fn row(self, [low, medium, high]: [[u8; 3]; 3]) -> [u8; 3] {
        match self {
            Self::High => high,
            Self::Low => low,
            Self::Medium => medium,
        }
    }
}

/// Pressed coffee with its water.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Puck {
    /// Water that flows before the main water.
    before:   Millilitres,
    /// Water that the coffee holds back.
    held:     Millilitres,
    /// Water of the pre-infusion.
    infusion: Millilitres,
    /// Main water.
    main:     Millilitres,
    /// Rise of the target in counts of the sensor until the first water.
    rise:     u16,
}

impl Puck {
    /// Create for coffee of `thickness`.
    fn new(seen: &Context, thickness: u16) -> Self {
        let brewing = seen.beverage.brewing();
        let held = held(thickness);
        let cup = seen.beverage.recipe.coffee;
        // The tank may have been empty, or the accessory was taken away.
        let is_cooled = cooling(seen).is_some() && seen.pumped > COOLED;
        let is_steam = seen.evaporation == Evaporation::Steam && !is_cooled;
        let usual = match brewing {
            Brewing::Cold | Brewing::Direct | Brewing::Pot => Millilitres::ZERO,
            Brewing::Slow => SLOW_INFUSION,
            Brewing::Usual => INFUSION,
        };
        let all = cup.saturating_add(held);
        let has_infusion = usual > Millilitres::ZERO;
        let (infusion, main) = if is_steam && has_infusion {
            (held.saturating_add(STEAM_REFILL), cup)
        } else if is_steam && brewing == Brewing::Cold {
            (Millilitres::ZERO, all)
        } else if is_steam {
            (Millilitres::ZERO, all.saturating_add(STEAM_REFILL))
        } else if usual > all {
            // More water for the pre-infusion than for the cup stays as it is.
            (usual, all)
        } else {
            (usual, all.saturating_sub(usual))
        };
        let is_primed = brewing == Brewing::Cold && is_steam;
        let before = if is_primed { STEAM_REFILL } else { infusion };
        Self { before, held, infusion, main, rise: reheating(seen) }
    }
}

/// Step of a brewing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Coffee {
    /// Pump the main water.
    Brew(Puck),
    /// Press what an interrupted grinding has left.
    Clear,
    /// Let the pressure fall.
    Drip,
    /// Heat with pressed coffee.
    Dwell(Puck),
    /// Eject the coffee.
    Eject,
    /// Pump more water through the same coffee.
    Extra,
    /// Grind.
    Grind,
    /// Move the brew unit home.
    Home,
    /// Pump the first water.
    Infuse(Puck),
    /// Wait before the first water.
    Lead(Puck),
    /// Press the coffee.
    Press,
    /// Replace the steam in the pipes before a cold brewing.
    Prime(Puck),
    /// Press coffee that has come loose, before the rest of the main water.
    Repress(Puck),
    /// Wait after the pre-infusion.
    Rest(Puck),
    /// Wait after grinding.
    Settle,
    /// Let the coffee soak.
    Steep(Puck),
    /// Press again.
    Tamp(Puck),
}

impl Coffee {
    /// Get the numbers of the step.
    pub const fn codes(self) -> Codes {
        match self {
            Self::Clear | Self::Home => Codes::new(Codes::GRINDING, 0),
            Self::Grind => Codes::new(Codes::GRINDING, 4),
            Self::Settle => Codes::new(Codes::GRINDING, 5),
            Self::Press | Self::Dwell(_) => Codes::new(Codes::GRINDING, 6),
            Self::Lead(puck) if puck.infusion.get() > 0 => Codes::new(Codes::GRINDING, 7),
            Self::Infuse(_) => Codes::new(Codes::BREWING, 8),
            Self::Rest(_) => Codes::new(Codes::BREWING, 9),
            Self::Lead(_) | Self::Prime(_) | Self::Steep(_) | Self::Tamp(_) => Codes::new(Codes::BREWING, 10),
            Self::Brew(_) | Self::Extra | Self::Repress(_) => Codes::new(Codes::BREWING, 11),
            Self::Drip => Codes::new(Codes::FINISHING, 13),
            Self::Eject => Codes::new(Codes::FINISHING, 14),
        }
    }

    /// Get the coffee in the cup of a main water of `pumped`, `None` before it.
    /// Water that replaces steam counts, too.
    pub const fn cup(self, seen: &Context) -> Option<Millilitres> {
        let Self::Brew(puck) = self else { return None };
        Some(puck.before.saturating_add(seen.pumped).saturating_sub(puck.held))
    }

    /// Whether a coffee without flow is ground too fine: some water has already
    /// passed it.
    pub fn is_wet(self, seen: &Context) -> bool {
        match self {
            Self::Brew(puck) => puck.infusion > Millilitres::ZERO || seen.pumped > MISSING,
            // The whole coffee has passed it.
            Self::Extra => true,
            // The first water after steam only fills the boiler.
            Self::Infuse(puck) => seen.pumped > puck.infusion.saturating_sub(puck.held).max(WETTING),
            Self::Clear
            | Self::Drip
            | Self::Dwell(_)
            | Self::Eject
            | Self::Grind
            | Self::Home
            | Self::Lead(_)
            | Self::Press
            | Self::Prime(_)
            | Self::Repress(_)
            | Self::Rest(_)
            | Self::Settle
            | Self::Steep(_)
            | Self::Tamp(_) => false,
        }
    }

    /// Whether the step waits for the refill of an empty tank.
    pub fn needs_refill(self, seen: &Context) -> bool {
        match self {
            Self::Brew(puck) => puck.main.saturating_sub(seen.pumped) > NEGLIGIBLE,
            Self::Infuse(_) | Self::Prime(_) => true,
            Self::Clear
            | Self::Drip
            | Self::Dwell(_)
            | Self::Eject
            | Self::Extra
            | Self::Grind
            | Self::Home
            | Self::Lead(_)
            | Self::Press
            | Self::Repress(_)
            | Self::Rest(_)
            | Self::Settle
            | Self::Steep(_)
            | Self::Tamp(_) => false,
        }
    }

    /// Get what follows the step.
    pub fn next(self, seen: &Context) -> Next<Self> {
        Next::Go(match self {
            Self::Clear => Self::Home,
            Self::Home if seen.beverage.recipe.dose.is_none() || seen.is_disposing => Self::Settle,
            Self::Home => Self::Grind,
            Self::Grind => Self::Settle,
            Self::Settle => Self::Press,
            Self::Press => match seen.thickness {
                Some(TOO_THICK..) => return Next::Abort(Abort::TooMuchCoffee),
                Some(thickness) if thickness < least(seen) => return Next::Abort(Abort::NoCoffee),
                thickness => Self::Dwell(Puck::new(seen, thickness.unwrap_or(0))),
            },
            Self::Dwell(puck) => Self::Lead(puck),
            Self::Lead(puck) if puck.infusion > Millilitres::ZERO => Self::Infuse(puck),
            Self::Lead(puck) if seen.evaporation == Evaporation::Steam && seen.beverage.is_cold() => Self::Prime(puck),
            Self::Infuse(puck) => Self::Rest(puck),
            Self::Rest(puck) => Self::Tamp(puck),
            Self::Tamp(puck) => Self::Steep(puck),
            Self::Lead(puck) | Self::Prime(puck) | Self::Repress(puck) | Self::Steep(puck) => Self::Brew(puck),
            Self::Brew(_) | Self::Extra => Self::Drip,
            Self::Drip => Self::Eject,
            Self::Eject => return Next::Done,
        })
    }

    /// Get the progress in percent.
    pub fn percent(self, seen: &Context) -> u8 {
        match self {
            Self::Clear | Self::Home | Self::Grind | Self::Settle | Self::Press | Self::Dwell(_) => 0,
            Self::Lead(puck) if puck.infusion > Millilitres::ZERO => 0,
            Self::Infuse(_) | Self::Lead(_) | Self::Prime(_) | Self::Rest(_) | Self::Tamp(_) | Self::Steep(_) => 5,
            Self::Brew(puck) | Self::Repress(puck) => {
                let share = u32::from(seen.pumped.get()).saturating_mul(95).checked_div(puck.main.get().into());
                share.map_or(100, |percent| percent.saturating_add(5).min(100).saturating_cast())
            },
            Self::Drip | Self::Eject | Self::Extra => 100,
        }
    }

    /// Get the demand of the step.
    pub fn phase(self, seen: &Context) -> Phase {
        let brewing = seen.beverage.brewing();
        let is_cold = brewing == Brewing::Cold;
        let valves: Valves = if is_cold { CLOSED } else { BREW_PATH };
        let warm = |heat| if is_cold { Heat::Off } else { heat };
        let preparing = warm(Heat::HeatUp(target(seen, PREPARING)));
        let infusing = |rise| warm(Heat::HeatUp(target(seen, INFUSING).saturating_add(rise)));
        let wet = warm(Heat::Wet(target(seen, INFUSING)));
        let pour = |volume: Millilitres, heated: Millilitres| {
            let pattern = match brewing {
                Brewing::Cold => Pattern::Cold,
                Brewing::Direct => Pattern::Direct,
                Brewing::Pot => Pattern::Pot,
                Brewing::Slow | Brewing::Usual => Pattern::Full,
            };
            let heat = if seen.pumped >= heated { Heat::Off } else { warm(Heat::Flow(target(seen, BREWING))) };
            Phase::pump(pattern, Amount::Volume(volume)).with_heat(heat).with_valves(valves)
        };
        match self {
            Self::Clear => Phase::moving(Stroke::Press).with_heat(preparing),
            Self::Home => Phase::moving(Stroke::Home).with_heat(preparing),
            Self::Grind => {
                let grind = |dose| Phase::grind(Grind::Dose(dose)).with_heat(preparing).with_valves(valves);
                seen.beverage.recipe.dose.map_or_else(|| Phase::wait(0), grind)
            },
            Self::Settle => Phase::wait(AFTER_GRINDING).with_heat(preparing).with_valves(valves),
            Self::Press => {
                let is_closed = seen.stroke.is_none_or(|top| seen.position.unwrap_or(0) >= top.saturating_sub(CLOSING));
                let heat = if is_closed { infusing(reheating(seen)) } else { preparing };
                Phase::moving(Stroke::Press).with_heat(heat).with_valves(valves).with_water(cooling(seen))
            },
            Self::Dwell(_) if is_cold => Phase::wait(DWELL),
            Self::Dwell(puck) => {
                Phase::warm(target(seen, INFUSING).saturating_add(puck.rise), DWELL).with_valves(valves)
            },
            Self::Lead(puck) => Phase::wait(LEAD).with_heat(infusing(puck.rise)).with_valves(valves),
            Self::Prime(_) => Phase::pump(Pattern::Full, Amount::Volume(STEAM_REFILL)).with_valves(valves),
            Self::Infuse(puck) => {
                let pattern = if brewing == Brewing::Slow { Pattern::Soak } else { Pattern::Full };
                Phase::pump(pattern, Amount::Volume(puck.infusion))
                    .with_heat(warm(Heat::Flow(target(seen, INFUSING))))
                    .with_valves(valves)
            },
            Self::Repress(_) => Phase::moving(Stroke::Press).with_valves(valves),
            Self::Rest(_) => Phase::wait(AFTER_INFUSION).with_heat(wet).with_valves(valves),
            Self::Tamp(_) => Phase::moving(Stroke::Press).with_heat(wet).with_valves(valves),
            Self::Steep(_) => Phase::wait(STEEPING.saturating_sub(seen.waited)).with_heat(wet).with_valves(valves),
            Self::Brew(puck) => pour(puck.main, puck.main.saturating_sub(LAST_WATER)),
            Self::Extra => pour(EXTRA, EXTRA_HEATED),
            Self::Drip => Phase::wait(DRIPPING).with_valves(valves),
            Self::Eject => {
                let heat = if seen.is_before_milk { Heat::SteamUp(milk::HOT) } else { Heat::Off };
                Phase::moving(Stroke::Home).with_heat(heat).with_valves(valves)
            },
        }
    }
}

/// Get the water that replaces what has evaporated and cools the boiler while
/// the brew unit moves. It needs an accessory. Without one the first water does
/// this after steam.
fn cooling(seen: &Context) -> Option<Water> {
    let is_fitted = !matches!(seen.accessory, Accessory::None | Accessory::Unknown);
    let volume = match seen.evaporation {
        Evaporation::Steam if !seen.beverage.is_cold() => STEAM_REFILL,
        Evaporation::Water if !seen.is_after_milk => MISSING,
        Evaporation::None | Evaporation::Steam | Evaporation::Water => return None,
    };
    (is_fitted && !seen.is_disposing).then_some(Water { amount: Amount::Volume(volume), pattern: Pattern::Cool })
}

/// Get the least thickness of enough coffee. Less than half of the dose means
/// that the beans have run out. The second try is brewed, because it also fills
/// the empty grinder.
fn least(seen: &Context) -> u16 {
    let dose = seen.beverage.recipe.dose.filter(|_| !seen.is_thrown);
    // nonzero: a constant.
    dose.map_or(TOO_THIN, |ordered| ordered.get().wrapping_div(DOSE_PER_EDGE).wrapping_shr(1).max(TOO_THIN))
}

/// Get the rise of the target after the cooling water. After steam the boiler
/// is still warm enough.
fn reheating(seen: &Context) -> u16 {
    if seen.evaporation == Evaporation::Water && cooling(seen).is_some() { REHEATING } else { 0 }
}

/// Get the temperature of the boiler before the rest of the water, that of the
/// first water.
pub const fn reheated(seen: &Context) -> Reading { target(seen, INFUSING) }

/// Get the temperature of the boiler while the machine is open, `None` for a
/// cold coffee.
pub fn waiting(seen: &Context) -> Option<Reading> { (!seen.beverage.is_cold()).then(|| target(seen, PREPARING)) }

/// Get the warmth of a waiting machine, which only falls. A machine that was
/// warm when it was switched on cools later.
pub fn cooled(warmth: Warmth, boiler: Option<Reading>, is_started_warm: bool) -> Warmth {
    // Below 60 and 70 °C, otherwise below 75 and 80 °C.
    let (cold, warm) = if is_started_warm { (296, 375) } else { (416, 457) };
    match (warmth, boiler.map_or(0, Reading::get)) {
        (Warmth::Cold, _) => Warmth::Cold,
        (_, shown) if shown < cold => Warmth::Cold,
        (_, shown) if shown < warm => Warmth::Warm,
        _ => warmth,
    }
}

/// Get the warmth of a machine that is switched on.
pub fn started(boiler: Option<Reading>) -> Warmth {
    match boiler.map_or(0, Reading::get) {
        HOT_AT_START.. => Warmth::Hot,
        WARM_AT_START.. => Warmth::Warm,
        _ => Warmth::Cold,
    }
}

/// Get the temperature of the boiler from `table`.
const fn target(seen: &Context, table: Table) -> Reading {
    let Table { fixed, rows } = table;
    let [hot, warm, cold] = if seen.beverage.recipe.is_fixed { fixed } else { seen.strength.row(rows) };
    let degrees = match seen.warmth {
        Warmth::Cold => cold,
        Warmth::Hot => hot,
        Warmth::Warm => warm,
    };
    let reading = Reading::at(Temperature::from_degrees(degrees));
    if seen.beverage.recipe.coffee.get() < LARGE { reading } else { reading.saturating_sub(LARGE_OFFSET) }
}
