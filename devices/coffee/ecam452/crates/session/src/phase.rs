//! What a step of a program asks for and when it ends.

use ecam_model::{
    demand::{Amount, Grind, Heat, Pattern, Stroke, Valves, Water},
    thermistor::Reading,
};

/// Longest wait for the EEPROM in ms before the program returns to standby.
pub const STORING: u32 = 60_000;

/// Both valves closed.
pub const CLOSED: Valves = Valves { boiler: false, outlet: false, spare: false };
/// Way through the brew unit.
pub const BREW_PATH: Valves = Valves { boiler: true, outlet: false, spare: false };
/// Way to the outlet.
pub const OUTLET_PATH: Valves = Valves { boiler: true, outlet: true, spare: false };
/// Way to the outlet past the boiler valve.
pub const SPOUT_PATH: Valves = Valves { boiler: false, outlet: true, spare: false };

/// End of a step.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Until {
    /// The sensor of the boiler shows at least this reading, and this many
    /// milliseconds have passed.
    Above(Reading, u32),
    /// The water is dispensed, or the sensor of the boiler shows at most this
    /// reading.
    Below(Reading),
    /// The grinder has run out.
    Ground,
    /// The brew unit has arrived, and the water is dispensed.
    Moved,
    /// The water is dispensed.
    Pumped,
    /// The water is dispensed, and this many milliseconds have passed.
    PumpedAfter(u32),
    /// The EEPROM has all changes.
    Stored(u32),
    /// The time of the step is over.
    Time,
    /// The user confirms.
    User,
    /// The boiler is hot, and this many milliseconds have passed.
    Warm(u32),
}

/// Demand of a step with its end.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Phase {
    /// Work of the grinder.
    pub grind:      Option<Grind>,
    /// Use of the boiler.
    pub heat:       Heat,
    /// Whether the pump goes on with the job of the step before.
    pub keeps_pump: bool,
    /// Longest time in ms. A job of an actuator without one ends by itself.
    pub limit:      Option<u32>,
    /// Movement of the brew unit.
    pub stroke:     Option<Stroke>,
    /// End.
    pub until:      Until,
    /// Valves.
    pub valves:     Valves,
    /// Water to pump.
    pub water:      Option<Water>,
}

impl Phase {
    /// Wait for the user with all loads off.
    pub const ASK: Self = Self::new(Until::User, None);
    /// Wait until the EEPROM has all changes.
    pub const STORE: Self = Self::stored(0);

    /// Run the grinder.
    pub const fn grind(grind: Grind) -> Self {
        let mut phase = Self::new(Until::Ground, None);
        phase.grind = Some(grind);
        phase
    }

    /// Move the brew unit.
    #[inline(never)]
    pub const fn moving(stroke: Stroke) -> Self {
        let mut phase = Self::new(Until::Moved, None);
        phase.stroke = Some(stroke);
        phase
    }

    /// Create a step without a demand.
    #[inline(never)]
    const fn new(until: Until, limit: Option<u32>) -> Self {
        Self {
            grind: None,
            heat: Heat::Off,
            keeps_pump: false,
            limit,
            stroke: None,
            until,
            valves: CLOSED,
            water: None,
        }
    }

    /// Wait until the boiler has reached `least` after at least `time` ms.
    #[inline(never)]
    pub const fn preheat(least: Reading, time: u32) -> Self { Self::new(Until::Above(least, time), None) }

    /// Pump `amount` in the rhythm of `pattern`.
    #[inline(never)]
    pub const fn pump(pattern: Pattern, amount: Amount) -> Self {
        let mut phase = Self::new(Until::Pumped, None);
        phase.water = Some(Water { amount, pattern });
        phase
    }

    /// Wait at least this many milliseconds and for verified writes.
    pub const fn stored(least: u32) -> Self { Self::new(Until::Stored(least), Some(STORING)) }

    /// Wait for `time` ms.
    #[inline(never)]
    pub const fn wait(time: u32) -> Self { Self::new(Until::Time, Some(time)) }

    /// Heat still water to `target` for at least `time` ms.
    pub const fn warm(target: Reading, time: u32) -> Self {
        Self::new(Until::Warm(time), None).with_heat(Heat::HeatUp(target))
    }

    /// Use the boiler for `heat`.
    #[inline(never)]
    pub const fn with_heat(mut self, heat: Heat) -> Self {
        self.heat = heat;
        self
    }

    /// End after `time` ms at the latest.
    pub const fn with_limit(mut self, time: u32) -> Self {
        self.limit = Some(time);
        self
    }

    /// Let the pump go on with the job of the step before.
    pub const fn with_same_water(mut self) -> Self {
        self.keeps_pump = true;
        self
    }

    /// Open `valves`.
    #[inline(never)]
    pub const fn with_valves(mut self, valves: Valves) -> Self {
        self.valves = valves;
        self
    }

    /// Pump `water`, too.
    #[inline(never)]
    pub const fn with_water(mut self, water: Option<Water>) -> Self {
        self.water = water;
        self
    }
}

/// Step as the radio module and the status frame number it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Codes {
    /// Step code of the status frame.
    pub step: u8,
    /// Step for the radio module.
    pub sub:  u8,
}

impl Codes {
    /// Step with water through the coffee.
    pub const BREWING: u8 = 0x0A;
    /// Step in which the user ended the part early.
    pub const ENDED: u8 = 0x1A;
    /// Question at the end of the descaling.
    pub const ENDED_DESCALING: u8 = 6;
    /// Step in which the user may have more of the same.
    pub const EXTENDABLE: u8 = 4;
    /// Step after the last water.
    pub const FINISHING: u8 = 0x0E;
    /// Step in which coffee is ground and pressed.
    pub const GRINDING: u8 = 9;
    /// Step between two parts that waits for the user.
    pub const PAUSED: u8 = 6;
    /// Step that prepares a part.
    pub const PREPARING: u8 = 8;
    /// Step that waits for the user.
    pub const WAITING: u8 = 3;

    /// Create from the step code and the number for the radio module.
    pub const fn new(step: u8, sub: u8) -> Self { Self { step, sub } }
}

/// What follows a step.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Next<S> {
    /// The part ends early.
    Abort(Abort),
    /// The part is complete.
    Done,
    /// Next step.
    Go(S),
}

impl<S> Next<S> {
    /// Wrap the next step.
    pub fn map<T, F>(self, wrap: F) -> Next<T>
    where
        F: FnOnce(S) -> T,
    {
        match self {
            Self::Abort(reason) => Next::Abort(reason),
            Self::Done => Next::Done,
            Self::Go(step) => Next::Go(wrap(step)),
        }
    }
}

/// Reason to end a part early.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Abort {
    /// The brew unit is not empty.
    Blocked,
    /// Hardly any coffee in the brew unit.
    NoCoffee,
    /// Too much coffee in the brew unit.
    TooMuchCoffee,
}
