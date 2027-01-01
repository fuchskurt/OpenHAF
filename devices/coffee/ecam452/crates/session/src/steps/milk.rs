//! Milk or steam.

use crate::{
    phase::{BREW_PATH, Next, OUTLET_PATH, Phase, Until},
    steps::{Context, coffee::STEAM_REFILL},
};
use ecam_model::{
    demand::{Amount, Heat, Pattern, Valves},
    observation::Accessory,
    report::Evaporation,
    thermistor::Reading,
    units::{Millilitres, Temperature},
    view::Step as Shown,
};

/// Temperature for hot milk and steam, and at the start of cold foam, whose
/// first water cools the boiler.
pub const HOT: Reading = Reading::at(Temperature::from_degrees(145));
/// Temperature for cold foam.
const COOL: Reading = Reading::at(Temperature::from_degrees(135));
/// Shortest milk time in tenths of a second.
pub const SHORTEST: u16 = 25;
/// Longest milk time in tenths of a second. The guard takes a longer steam for
/// a fault.
const LONGEST: u16 = 750;
/// Duration in ms of the first water.
const FLASH: u32 = 500;
/// Duration in ms of the first steam, which goes through the brew unit.
const PURGE: u32 = 1_500;
/// Time in ms in which the pressure falls through the brew unit.
const DRAINING: u32 = 2_500;
/// Time in ms after which the target of the steam falls by a count.
const FALLING: u32 = 500;
/// Cold water in ml after a fault of the boiler.
const CHILL: Millilitres = Millilitres::new(5);
/// Longest time in ms for the cold water.
const CHILLING: u32 = 4_000;

/// Step of the milk.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Milk {
    /// Cool the boiler after a fault of its sensor, with these valves open.
    Chill(Valves),
    /// Cool and fill the boiler for the next coffee.
    Cool,
    /// Let the pressure fall through the brew unit.
    Drain,
    /// Use up the steam without pump and heater.
    Fade,
    /// Make the first steam.
    Flash,
    /// Foam the milk.
    Froth,
    /// Blow water out of the pipes.
    Purge,
    /// Foam the milk with the heater off.
    Tail,
    /// Heat the boiler.
    Warm,
}

impl Milk {
    /// Get what follows if the reserve of the tank is used up, `None` for the
    /// end of the part.
    pub const fn exhausted(self) -> Option<Self> {
        if matches!(self, Self::Froth | Self::Tail) { Some(Self::Fade) } else { None }
    }

    /// Get what follows the step.
    pub fn next(self, seen: &Context) -> Next<Self> {
        Next::Go(match self {
            Self::Warm => Self::Flash,
            Self::Flash => Self::Purge,
            Self::Purge => Self::Froth,
            Self::Froth => Self::Tail,
            Self::Tail => Self::Fade,
            Self::Fade if cools(seen) => Self::Cool,
            Self::Fade => Self::Drain,
            Self::Chill(_) | Self::Cool | Self::Drain => return Next::Done,
        })
    }

    /// Get the demand of the step.
    pub fn phase(self, seen: &Context) -> Phase {
        let Times { fade, froth, tail } = Times::new(seen.beverage.recipe.milk.saturating_sub(seen.served));
        let heat = Heat::Steam(seen.steam);
        match self {
            Self::Chill(Valves { boiler: _, outlet }) => Phase::wait(CHILLING)
                .with_water(Phase::pump(Pattern::Full, Amount::Volume(CHILL)).water)
                .with_valves(Valves { boiler: true, outlet }),
            Self::Warm => Phase::warm(HOT, 0).with_heat(Heat::SteamUp(HOT)).with_valves(BREW_PATH),
            Self::Flash => Phase::pump(Pattern::SteamStart, Amount::Time(FLASH)).with_heat(heat).with_valves(BREW_PATH),
            Self::Purge => {
                let time = PURGE.saturating_add(froth).saturating_add(tail).saturating_cast();
                let phase = Phase::pump(Pattern::Steam, Amount::Time(time)).with_heat(heat).with_valves(BREW_PATH);
                Phase { until: Until::Time, ..phase }.with_limit(PURGE)
            },
            Self::Froth => Phase::wait(froth).with_same_water().with_heat(heat).with_valves(OUTLET_PATH),
            Self::Tail => {
                Phase { until: Until::Pumped, limit: None, ..Phase::wait(0) }.with_same_water().with_valves(OUTLET_PATH)
            },
            Self::Fade => Phase::wait(fade).with_valves(OUTLET_PATH),
            // The open brew unit leads this water past the ground coffee.
            Self::Cool => {
                let phase = Phase::pump(Pattern::Chill, Amount::Volume(STEAM_REFILL)).with_valves(BREW_PATH);
                Phase { until: Until::PumpedAfter(DRAINING), ..phase }
            },
            Self::Drain => Phase::wait(DRAINING).with_valves(BREW_PATH),
        }
    }

    /// Get what the step does for the state.
    pub const fn shown(self) -> Shown {
        match self {
            Self::Chill(_) | Self::Cool | Self::Drain => Shown::Finish,
            Self::Fade | Self::Flash | Self::Froth | Self::Purge | Self::Tail => Shown::Milk,
            Self::Warm => Shown::Heat,
        }
    }
}

/// Durations of the milk in ms.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Times {
    /// Without pump and heater.
    fade:  u32,
    /// With pump and heater.
    froth: u32,
    /// With the pump alone.
    tail:  u32,
}

impl Times {
    /// Split a milk time in tenths of a second.
    fn new(milk: u16) -> Self {
        let total = milk.clamp(SHORTEST, LONGEST);
        let heated = if total > 80 { total.saturating_sub(70) } else { 10 };
        let pumped = if total >= 66 { total.saturating_sub(55) } else { 10 };
        let ms = |tenths: u16| u32::from(tenths).saturating_mul(100);
        Self { fade: ms(total.saturating_sub(pumped)), froth: ms(heated), tail: ms(pumped.saturating_sub(heated)) }
    }
}

/// Whether water cools and fills the boiler for the next coffee. With little
/// water in the tank the coffee does it.
fn cools(seen: &Context) -> bool {
    seen.is_before_coffee && !seen.beverage.is_cold() && !seen.is_water_low && seen.evaporation == Evaporation::Steam
}

/// Get the target of the steam `age` ms after its start. With a milk container
/// it falls from the `raised` target of the heat-up to that of `accessory`. At
/// the spout it is the usual one at once, because a long steam would come too
/// near to the limit of the guard.
pub fn falling(raised: Option<Reading>, accessory: Accessory, age: u32) -> Reading {
    let steps = age.checked_div(FALLING).unwrap_or(0).saturating_add(1).saturating_cast();
    let target = target(accessory);
    let has_milk = matches!(accessory, Accessory::ColdMilk | Accessory::HotMilk);
    raised.map_or(target, |higher| if has_milk { higher.saturating_sub(steps).max(target) } else { target })
}

/// Get the temperature for milk with `accessory`.
const fn target(accessory: Accessory) -> Reading { if matches!(accessory, Accessory::ColdMilk) { COOL } else { HOT } }

#[cfg(test)]
mod tests {
    use super::{Times, falling};
    use ecam_model::{observation::Accessory, thermistor::Reading, units::Temperature};

    #[test]
    fn the_times_add_up_to_the_milk_time() {
        for milk in [25_u16, 30, 65, 66, 80, 81, 200, 750] {
            let Times { fade, froth, tail } = Times::new(milk);
            let sum = fade.strict_add(froth).strict_add(tail);
            assert_eq!(sum, u32::from(milk).strict_mul(100), "{milk} tenths of a second");
            assert!(froth >= 1_000, "at least a second of steam for {milk}");
        }
        assert_eq!(Times::new(0), Times::new(25), "the shortest time");
        assert_eq!(Times::new(u16::MAX), Times::new(750), "the longest time");
    }

    #[test]
    fn the_heater_stops_before_the_pump() {
        assert_eq!(Times::new(200), Times { fade: 5_500, froth: 13_000, tail: 1_500 }, "20 s of milk");
    }

    #[test]
    fn a_raised_target_falls_by_a_count_each_half_second() {
        let raised = Some(Reading::new(861));
        for (age, target) in [(0, 860), (499, 860), (500, 859), (4_000, 852), (4_500, 851)] {
            assert_eq!(falling(raised, Accessory::HotMilk, age), Reading::new(target), "after {age} ms");
        }
        let [cold, hot] = [135, 145].map(|degrees| Reading::at(Temperature::from_degrees(degrees)));
        assert_eq!(falling(raised, Accessory::HotMilk, 99_000), hot, "the end");
        assert_eq!(falling(None, Accessory::ColdMilk, 0), cold, "not raised");
        assert_eq!(falling(raised, Accessory::Spout, 99_000), hot, "steam without milk");
    }
}
