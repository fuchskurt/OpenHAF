//! What the running program asks of the actuators.

use crate::{
    thermistor::Reading,
    time::Millis,
    units::{Milligrams, Millilitres},
};

/// Number of a job. An order with the number of the last one does not start it
/// again.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub struct Job(u8);

impl Job {
    /// Get the number of the next job.
    #[inline]
    #[must_use = "the number is only made"]
    pub const fn next(self) -> Self { Self(self.0.wrapping_add(1)) }
}

/// Job with its content.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Order<T> {
    /// Number of the job.
    pub job:  Job,
    /// Content of the job.
    pub task: T,
}

/// Work of the grinder.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Grind {
    /// Grind a dose.
    Dose(Milligrams),
    /// Grind the rest of the dose that was interrupted.
    Resume,
}

/// Direction of the brew unit. Each has a relay.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Direction {
    /// To the home switch, PA12.
    Down,
    /// To the upper switch, PA11.
    Up,
}

/// Movement of the brew unit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stroke {
    /// To the home switch.
    Home,
    /// Up until the upper switch reports pressure, and learn the position as
    /// the empty stroke. Only for a unit without coffee.
    Measure,
    /// To a position in encoder edges above home.
    Move(u16),
    /// To the position for the removal of the brew unit, always from above.
    Park,
    /// Up until the upper switch reports pressure.
    Press,
}

/// Use of the boiler. The targets are readings of its sensor, as in the tables
/// of the original firmware.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Heat {
    /// Heat water that flows. Without flow the heater is off.
    Flow(Reading),
    /// Heat once with full power for the time that the boiler takes to the
    /// target, then turn off.
    HeatUp(Reading),
    /// Hold still water.
    Hold(Reading),
    /// Off.
    #[default]
    Off,
    /// Hold the temperature while the pump makes steam. A new target changes
    /// nothing else.
    Steam(Reading),
    /// Heat once for steam. A boiler near the target gets a higher one.
    SteamUp(Reading),
    /// Hold the boiler while the coffee soaks.
    Wet(Reading),
}

impl Heat {
    /// Whether the boiler makes steam or gets ready for it.
    #[inline]
    #[must_use = "the use is only read"]
    pub const fn is_steam(self) -> bool { matches!(self, Self::Steam(_) | Self::SteamUp(_)) }

    /// Get the target.
    #[inline]
    #[must_use = "the use is only read"]
    pub const fn target(self) -> Option<Reading> {
        match self {
            Self::Flow(target)
            | Self::HeatUp(target)
            | Self::Hold(target)
            | Self::Steam(target)
            | Self::SteamUp(target)
            | Self::Wet(target) => Some(target),
            Self::Off => None,
        }
    }
}

/// Rhythm of the pump.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pattern {
    /// Every half wave with a long time for the first flow, for cooling the
    /// boiler after steam.
    Chill,
    /// 126 of 250 half waves, for cleaning the milk circuit.
    Clean,
    /// 4 of 22 half waves, for cold brew.
    Cold,
    /// 6 of 20 half waves, for rinsing the brew unit with cold water.
    ColdRinse,
    /// 16 of 32 half waves, for cooling the boiler while the brew unit moves.
    Cool,
    /// 12 of 26 half waves, for descaling.
    Descale,
    /// Every half wave with a short time for the flow, for a long coffee.
    Direct,
    /// Every half wave without a check of the flow, until the tank is empty.
    Drain,
    /// 32 of 40 half waves, for hot water through the empty brew unit.
    Fill,
    /// Every half wave with a long time for the first flow, for rinsing the
    /// water filter.
    Filter,
    /// Every half wave, for coffee.
    Full,
    /// 200 of 500 half waves, for a coffee pot. At 60 Hz it is 250 of 625.
    Pot,
    /// Every half wave without a check of the flow, for filling an empty
    /// circuit.
    Prime,
    /// Every half wave without a check of the flow for at most 10 s, after a
    /// job without flow. 38 ml show that water flows again.
    Retry,
    /// 12 of 50 half waves, for a slow pre-infusion.
    Soak,
    /// 4 of 60 half waves, for steam.
    Steam,
    /// 16 of 26 half waves, for the first water of the steam.
    SteamStart,
    /// 8 of 90 half waves, for descaling in drops.
    Trickle,
    /// 12 of 20 half waves, for hot water.
    Water,
    /// 8 of 20 half waves, for tea at a low temperature.
    WeakTea,
}

/// End of a pump job.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Amount {
    /// Until the reserve below the low level of the tank is used up.
    Rest,
    /// What the last job had left when it was stopped or failed. Its volume
    /// goes on, too.
    Resume,
    /// After milliseconds.
    Time(u32),
    /// After a volume.
    Volume(Millilitres),
}

/// Pump job.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Water {
    /// End of the job.
    pub amount:  Amount,
    /// Rhythm of the pump.
    pub pattern: Pattern,
}

/// Valves, both closed at rest.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Valves {
    /// Valve 1 in the hot path, PA15.
    pub boiler: bool,
    /// Valve 2 to the outlet for hot water and steam, PD0.
    pub outlet: bool,
}

/// Auxiliary supply of flow meter, encoder and the code of the accessory.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Auxiliary {
    /// Off.
    Off,
    /// On since this time.
    On(Millis),
}

impl Auxiliary {
    /// Time in milliseconds until the sensors are steady. The pin follows up to
    /// 10 ms after the decision.
    const SETTLING: u32 = 110;

    /// Whether the sensors are steady. Without it nothing of them counts, and
    /// no load may be on.
    #[inline]
    #[must_use = "the state is only read"]
    pub const fn is_steady(self, now: Millis) -> bool {
        matches!(self, Self::On(since) if now.since(since) >= Self::SETTLING)
    }
}

impl Default for Auxiliary {
    #[inline]
    fn default() -> Self { Self::On(Millis::START) }
}

/// Demand of the running program. The default turns everything off.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Demand {
    /// Movement of the brew unit, `None` stops it.
    pub brew:    Option<Order<Stroke>>,
    /// Dose to grind, `None` stops the grinder.
    pub grinder: Option<Order<Grind>>,
    /// Use of the boiler.
    pub heat:    Heat,
    /// Water to pump, `None` stops the pump.
    pub pump:    Option<Order<Water>>,
    /// Valves.
    pub valves:  Valves,
}

#[cfg(test)]
mod tests {
    use super::Auxiliary;
    use crate::time::Millis;

    #[test]
    fn a_supply_needs_its_time() {
        let supply = Auxiliary::On(Millis::new(1_000));
        assert!(!supply.is_steady(Millis::new(1_109)), "not yet");
        assert!(supply.is_steady(Millis::new(1_110)), "steady");
        assert!(!Auxiliary::Off.is_steady(Millis::new(1_110)), "off");
    }
}
