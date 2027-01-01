//! Descaling in the amounts and the order of the original firmware.

use crate::{
    phase::{BREW_PATH, Next, OUTLET_PATH, Phase, SPOUT_PATH},
    steps::{Context, repair::PRIMING},
};
use ecam_model::{
    demand::{Amount, Heat, Pattern, Stroke, Water},
    thermistor::Reading,
    units::{Millilitres, Temperature},
    view::Step as Shown,
};

/// Temperature of the water.
const TARGET: Reading = Reading::at(Temperature::from_degrees(80));
/// Temperature of the boiler at the end.
const FINAL: Reading = Reading::at(Temperature::from_degrees(90));
/// Time in ms before the first water.
const LEAD: u32 = 3_000;
/// Pause in ms at the end.
const PAUSE: u32 = 2_000;
/// Place of the entry that empties the tank of the solution.
const EMPTYING: u8 = 28;
/// First place of the rinse with fresh water.
const RINSING: u8 = 29;
/// Share of the program in percent at the end of the solution.
const SOLVED: u8 = 50;
/// Least solution that counts as a descaling.
const ENOUGH: Millilitres = Millilitres::new(456);
/// Place from which the refills count.
const RECOUNT: u8 = 33;
/// Place before it.
const BEFORE_RECOUNT: u8 = 32;
/// Place of the entry that empties the tank of the rinse water.
const LAST: u8 = 43;
/// First place with cold water.
const COLD: u8 = 37;
/// Times the tank has to run empty after its refill.
const ROUNDS: u8 = 3;

/// Entries in their order.
const ENTRIES: [Entry; 44] = [
    entry(Work::Press, Way::Both),
    entry(Work::Pump(Pattern::Descale, 45), Way::Both),
    entry(Work::Home, Way::Both),
    entry(Work::Pump(Pattern::Descale, 74), Way::Both),
    entry(Work::Soak(15), Way::Both),
    entry(Work::Press, Way::Both),
    entry(Work::Pump(Pattern::Descale, 45), Way::Both),
    entry(Work::Home, Way::Both),
    entry(Work::Pump(Pattern::Descale, 74), Way::Both),
    entry(Work::Soak(15), Way::Both),
    entry(Work::Pump(Pattern::Trickle, 11), Way::Both),
    entry(Work::Pump(Pattern::Trickle, 11), Way::Outlet),
    entry(Work::Pump(Pattern::Trickle, 33), Way::Brew),
    entry(Work::Pump(Pattern::Trickle, 22), Way::Both),
    entry(Work::Soak(15), Way::Both),
    entry(Work::Press, Way::Both),
    entry(Work::Pump(Pattern::Descale, 56), Way::Both),
    entry(Work::Home, Way::Both),
    entry(Work::Pump(Pattern::Descale, 37), Way::Both),
    entry(Work::Pump(Pattern::Descale, 11), Way::Outlet),
    entry(Work::Pump(Pattern::Descale, 37), Way::Brew),
    entry(Work::Soak(15), Way::Both),
    entry(Work::Pump(Pattern::Trickle, 200), Way::Both),
    entry(Work::Pump(Pattern::Trickle, 11), Way::Brew),
    entry(Work::Pump(Pattern::Trickle, 11), Way::Both),
    entry(Work::Pump(Pattern::Trickle, 11), Way::Outlet),
    entry(Work::Pump(Pattern::Trickle, 11), Way::Brew),
    entry(Work::Soak(5), Way::Both),
    entry(Work::Rest(Pattern::Trickle), Way::Both),
    entry(Work::Home, Way::Both),
    entry(Work::Pump(Pattern::Full, 50), Way::Both),
    entry(Work::Press, Way::Both),
    entry(Work::Pump(Pattern::Full, 118), Way::Both),
    entry(Work::Home, Way::Both),
    entry(Work::Pump(Pattern::Full, 50), Way::Both),
    entry(Work::Pump(Pattern::Full, 14), Way::Outlet),
    entry(Work::Pump(Pattern::Full, 33), Way::Brew),
    entry(Work::Press, Way::Both),
    entry(Work::Pump(Pattern::Full, 762), Way::Both),
    entry(Work::Home, Way::Both),
    entry(Work::Pump(Pattern::Full, 273), Way::Both),
    entry(Work::Pump(Pattern::Full, 85), Way::Outlet),
    entry(Work::Pump(Pattern::Full, 273), Way::Brew),
    entry(Work::Rest(Pattern::Full), Way::Both),
];

/// Work of an entry.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Work {
    /// Move the brew unit home.
    Home,
    /// Press the brew unit.
    Press,
    /// Pump ml.
    Pump(Pattern, u16),
    /// Pump until the tank is empty.
    Rest(Pattern),
    /// Wait for seconds.
    Soak(u8),
}

/// Way of the water.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Way {
    /// To the outlet and through the brew unit.
    Both,
    /// Through the brew unit.
    Brew,
    /// To the outlet past the boiler valve.
    Outlet,
}

/// Entry of the program.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Entry {
    /// Way of the water.
    way:  Way,
    /// Work.
    work: Work,
}

/// Place in the program.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Place {
    /// Index of the entry.
    index: u8,
    /// Times the tank ran empty in the rinse, from 1.
    round: u8,
}

impl Place {
    /// Get the place after the water has ended once more.
    const fn emptied(self) -> Self {
        // The solution is not rinse water.
        if self.index < RINSING { self } else { Self { round: self.round.saturating_add(1), ..self } }
    }

    /// Get the entry.
    fn entry(self) -> Entry { ENTRIES.get(usize::from(self.index)).copied().unwrap_or(entry(Work::Soak(0), Way::Both)) }

    /// Get the use of the boiler, which is off without flow.
    const fn heat(self) -> Heat { if self.index < COLD { Heat::Flow(TARGET) } else { Heat::Off } }

    /// Whether the tank ran empty often enough at the last entry.
    const fn is_last(self) -> bool { self.index >= LAST && self.round >= ROUNDS }

    /// Create for the entry with `index`.
    const fn new(index: u8) -> Self { Self { index, round: 1 } }
}

/// Effect of the solution.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Effect {
    /// Enough for a descaling.
    Full,
    /// Too little. The reminder stays.
    Weak,
}

/// Solution in the water circuit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bath {
    /// None has flowed.
    Dry,
    /// Tank and circuit have solution, of which this much has flowed.
    Filled(Millilitres),
    /// It is used up, and fresh water follows.
    Spent(Effect),
}

impl Bath {
    /// Get the state after `volume` more of the solution has flowed.
    pub const fn pumped(self, volume: Millilitres) -> Self {
        match self {
            Self::Dry => Self::Filled(volume),
            Self::Filled(before) => Self::Filled(before.saturating_add(volume)),
            Self::Spent(_) => self,
        }
    }

    /// Get the state after a restart or a change of the marker. Nobody knows
    /// how much solution has flowed, and it counts as enough.
    pub const fn restored(is_descaling: bool) -> Self { if is_descaling { Self::Filled(ENOUGH) } else { Self::Dry } }

    /// Get the state at the question for fresh water.
    pub const fn spent(self) -> Self {
        match self {
            Self::Dry => Self::Spent(Effect::Weak),
            Self::Filled(volume) if volume.get() < ENOUGH.get() => Self::Spent(Effect::Weak),
            Self::Filled(_) => Self::Spent(Effect::Full),
            Self::Spent(_) => self,
        }
    }
}

/// How the solution has ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Solution {
    /// No water flowed, or the tank was taken out with a low level.
    Broken,
    /// The reserve of the tank is used up. The rinse needs a higher level.
    Spent,
}

/// Step of the descaling.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Descale {
    /// No water flowed at an entry. The user looks for the reason.
    Dry(Place),
    /// Everything is done. The user confirms.
    Finish,
    /// Fill the water circuit again before the rest of an entry, while the brew
    /// unit goes home.
    Prime(Place),
    /// Wait until the user has filled the tank with water for the rest.
    Refill(Place),
    /// Wait until the user has rinsed the tank and filled it with water.
    Refresh(Solution),
    /// Pause at the end.
    Rest,
    /// Wait for the user after a descaling that was not finished.
    Resume,
    /// Move the brew unit home before the rest of the solution.
    Return(Place),
    /// Work on an entry.
    Run(Place),
    /// Wait before the first water.
    Start,
    /// Wait until the EEPROM has the counters.
    Store,
    /// Heat the boiler at the end.
    Warm,
}

impl Descale {
    /// Get what follows if no water flows.
    pub const fn dried(self) -> Option<Self> {
        match self {
            // The user has mixed enough solution.
            Self::Run(Place { index: EMPTYING, round: _ }) => Some(Self::Refresh(Solution::Broken)),
            Self::Run(place) | Self::Prime(place) => {
                let emptied = place.emptied();
                Some(if emptied.is_last() { Self::Finish } else { Self::Dry(emptied) })
            },
            Self::Dry(_)
            | Self::Finish
            | Self::Refill(_)
            | Self::Refresh(_)
            | Self::Rest
            | Self::Resume
            | Self::Return(_)
            | Self::Start
            | Self::Store
            | Self::Warm => None,
        }
    }

    /// Get what follows if the reserve of the tank is used up.
    pub const fn exhausted(self) -> Option<Self> {
        match self {
            // The solution is used up early.
            Self::Run(Place { index: ..RINSING, round: _ }) | Self::Prime(Place { index: ..RINSING, round: _ }) => {
                Some(Self::Refresh(Solution::Spent))
            },
            Self::Run(place) | Self::Prime(place) => {
                let emptied = place.emptied();
                Some(if emptied.is_last() { Self::Finish } else { Self::Refill(emptied) })
            },
            Self::Dry(_)
            | Self::Finish
            | Self::Refill(_)
            | Self::Refresh(_)
            | Self::Rest
            | Self::Resume
            | Self::Return(_)
            | Self::Start
            | Self::Store
            | Self::Warm => None,
        }
    }

    /// Whether the user has done what the step waits for.
    pub const fn is_prepared(self, seen: &Context) -> bool {
        !matches!(self, Self::Refill(_) | Self::Refresh(Solution::Spent)) || !seen.is_water_low
    }

    /// Whether only time passes, also without tank, grounds container and
    /// spout.
    pub fn is_resting(self) -> bool {
        match self {
            Self::Run(place) => matches!(place.entry().work, Work::Soak(_)),
            Self::Rest | Self::Start | Self::Store => true,
            Self::Dry(_)
            | Self::Finish
            | Self::Prime(_)
            | Self::Refill(_)
            | Self::Refresh(_)
            | Self::Resume
            | Self::Return(_)
            | Self::Warm => false,
        }
    }

    /// Whether the step pumps solution.
    pub const fn is_solution(self) -> bool { matches!(self, Self::Run(place) if place.index < RINSING) }

    /// Whether the step waits for a confirmation after a pause.
    pub const fn is_supervised(self) -> bool { matches!(self, Self::Prime(_) | Self::Return(_) | Self::Run(_)) }

    /// Whether the spout has to be at the outlet.
    pub fn needs_spout(self) -> bool { self.is_supervised() && !self.is_resting() }

    /// Get what follows the step.
    pub const fn next(self) -> Next<Self> {
        Next::Go(match self {
            Self::Dry(place) => Self::Prime(place),
            Self::Finish => Self::Warm,
            Self::Prime(place) | Self::Refill(place) | Self::Return(place) => Self::Run(place),
            Self::Refresh(_) => Self::Run(Place::new(RINSING)),
            Self::Rest => Self::Store,
            Self::Resume => Self::Return(Place::new(EMPTYING)),
            Self::Run(Place { index: EMPTYING, round: _ }) => Self::Refresh(Solution::Spent),
            Self::Run(place @ Place { index: LAST.., round: _ }) => {
                let emptied = place.emptied();
                if emptied.is_last() { Self::Finish } else { Self::Refill(emptied) }
            },
            Self::Run(Place { index: BEFORE_RECOUNT, round: _ }) => Self::Run(Place::new(RECOUNT)),
            Self::Run(Place { index, round }) => Self::Run(Place { index: index.saturating_add(1), round }),
            Self::Start => Self::Run(Place::new(0)),
            Self::Store => return Next::Done,
            Self::Warm => Self::Rest,
        })
    }

    /// Get the share of the program in percent that is done: 50 for the
    /// solution, then 28 for the entries of the rinse and 10 for each time the
    /// tank ran empty.
    pub fn percent(self) -> u8 {
        let place = match self {
            Self::Resume | Self::Start => return 0,
            Self::Refresh(_) => return SOLVED,
            Self::Finish | Self::Rest | Self::Store | Self::Warm => return 100,
            Self::Dry(place) | Self::Prime(place) | Self::Refill(place) | Self::Return(place) | Self::Run(place) => {
                place
            },
        };
        let Some(rinsed) = place.index.checked_sub(RINSING) else {
            let share = u16::from(place.index).saturating_mul(SOLVED.into());
            return share.checked_div(RINSING.into()).unwrap_or_default().saturating_cast();
        };
        let rounds = place.round.saturating_sub(1).saturating_mul(10);
        SOLVED.saturating_add(rinsed.saturating_mul(2)).saturating_add(rounds).min(99)
    }

    /// Get the demand of the step.
    pub fn phase(self) -> Phase {
        let place = match self {
            Self::Dry(_) | Self::Finish | Self::Refill(_) | Self::Refresh(_) | Self::Resume => return Phase::ASK,
            Self::Prime(place) => {
                let water = Water { amount: Amount::Volume(PRIMING), pattern: Pattern::Retry };
                return Phase::moving(Stroke::Home)
                    .with_water(Some(water))
                    .with_heat(place.heat())
                    .with_valves(OUTLET_PATH);
            },
            Self::Rest => return Phase::wait(PAUSE),
            Self::Return(_) => return Phase::moving(Stroke::Home).with_heat(Heat::Flow(TARGET)),
            Self::Run(place) => place,
            Self::Start => return Phase::stored(LEAD),
            Self::Store => return Phase::STORE,
            Self::Warm => return Phase::warm(FINAL, 0),
        };
        let Entry { way, work } = place.entry();
        let phase = match work {
            Work::Home => Phase::moving(Stroke::Home),
            Work::Press => Phase::moving(Stroke::Press),
            Work::Pump(pattern, volume) => Phase::pump(pattern, Amount::Volume(Millilitres::new(volume))),
            Work::Rest(pattern) => Phase::pump(pattern, Amount::Rest),
            Work::Soak(seconds) => Phase::wait(u32::from(seconds).saturating_mul(1_000)),
        };
        phase.with_heat(place.heat()).with_valves(match way {
            Way::Both => OUTLET_PATH,
            Way::Brew => BREW_PATH,
            Way::Outlet => SPOUT_PATH,
        })
    }

    /// Get the index of the entry that the step belongs to.
    pub const fn place(self) -> Option<u8> {
        match self {
            Self::Dry(place) | Self::Prime(place) | Self::Refill(place) | Self::Return(place) | Self::Run(place) => {
                Some(place.index)
            },
            Self::Finish | Self::Refresh(_) | Self::Rest | Self::Resume | Self::Start | Self::Store | Self::Warm => {
                None
            },
        }
    }

    /// Get what follows when the tank is taken out: the end of the solution if
    /// it was nearly used up.
    pub const fn removed(self, seen: &Context) -> Option<Self> {
        if seen.is_water_low && matches!(self, Self::Run(Place { index: EMPTYING, round: _ })) {
            Some(Self::Refresh(Solution::Broken))
        } else {
            None
        }
    }

    /// Get the step again from its start after a pause at the end of the
    /// solution, for which the brew unit has to be home.
    pub const fn repeated(self) -> Option<Self> {
        if let Self::Run(place @ Place { index: EMPTYING, round: _ }) = self { Some(Self::Return(place)) } else { None }
    }

    /// Get the question of a descaling that goes on with `bath`.
    pub const fn resumed(bath: Bath, is_water_low: bool) -> Self {
        match bath {
            Bath::Dry | Bath::Filled(_) => Self::Resume,
            Bath::Spent(_) if is_water_low => Self::Refresh(Solution::Spent),
            Bath::Spent(_) => Self::Refresh(Solution::Broken),
        }
    }

    /// Get what the step does for the state.
    pub const fn shown(self) -> Shown {
        match self {
            Self::Dry(_) | Self::Finish | Self::Refill(_) | Self::Refresh(_) | Self::Resume => Shown::Wait,
            Self::Prime(place) | Self::Return(place) | Self::Run(place) => {
                if place.index < RINSING {
                    Shown::Descale
                } else {
                    Shown::Rinse
                }
            },
            Self::Rest => Shown::Finish,
            Self::Start | Self::Store => Shown::Store,
            Self::Warm => Shown::Heat,
        }
    }
}

/// Create an entry.
const fn entry(work: Work, way: Way) -> Entry { Entry { way, work } }

#[cfg(test)]
mod tests {
    use super::{Descale, ENTRIES, LAST, Place, ROUNDS, Solution, Work};
    use crate::phase::Next;

    #[test]
    fn the_share_rises_to_the_end() {
        let mut step = Descale::Start;
        let mut last = 0;
        for _ in 0..100_u8 {
            let share = step.percent();
            assert!(share >= last && share <= 100, "{share} after {last} at {step:?}");
            last = share;
            match step.next() {
                Next::Go(next) => step = next,
                Next::Abort(_) | Next::Done => break,
            }
        }
        assert_eq!((step, last), (Descale::Store, 100), "the end");
        let rinse = Descale::Refill(Place { index: LAST, round: ROUNDS });
        assert_eq!([Descale::Refresh(Solution::Spent).percent(), rinse.percent()], [50, 98], "the questions");
    }

    /// Sum up the ml of `entries`.
    fn volume(entries: &[super::Entry]) -> u16 {
        entries
            .iter()
            .map(|entry| match entry.work {
                Work::Pump(_, volume) => volume,
                Work::Home | Work::Press | Work::Rest(_) | Work::Soak(_) => 0,
            })
            .fold(0, u16::strict_add)
    }

    #[test]
    fn the_amounts_are_those_of_the_original() {
        let (solution, water) = ENTRIES.split_at(29);
        assert_eq!(volume(solution), 700, "solution");
        assert_eq!(volume(water), 1_658, "fresh water");
        assert_eq!(ENTRIES.len(), usize::from(LAST).strict_add(1), "the last entry");
    }
}
