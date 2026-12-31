//! Boiler with its sensor. Temperatures are in microkelvins above 0 °C.
//!
//! It is a model for tests, fitted to reports of an ECAM452.67.G with a cold
//! start, milk, cleaning and rest, and to the weight of the water that it took.

use crate::defect::Sensor;
use ecam_model::{thermistor::Reading, units::Temperature};

/// Temperature of the room.
const ROOM: i64 = 23_000_000;
/// Temperature from which water without pressure boils.
const BOILING: i64 = 100_000_000;
/// Heat that warms 1 ml by 1 K, in hundredths of a joule.
const WARMING: i64 = 419;
/// Heat that turns 1 ml of water of 100 °C into steam, in joules.
const STEAM: i64 = 2_257;
/// Heat by which hotter water needs less, in millijoules for 1 ml and 1 K.
const RELIEF: i64 = 2_800;
/// Heat capacity that the boiler loses with its water, in joules per kelvin:
/// 365 less 319 in the original firmware.
const WATER: i64 = 46;
/// Steps of the converter for each count of 10 bits.
pub const FINE: u16 = 64;
/// Reading at 200 °C, where the table of the firmware ends.
const LAST: u16 = 963;
/// Temperature of [`LAST`].
const LAST_TEMPERATURE: i64 = 200_000_000;
/// Temperature from which boiling stirs the closed water, as measured.
const STIRRED: i64 = 100_000_000;
/// Time in ms for which water that flowed still moves, longer than the pause
/// of the pump with steam.
const MOVING: u16 = 1_000;
/// Time constant in ms with which a detached sensor cools.
const COOLING: i64 = 8_000;

/// Properties of a boiler.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Build {
    /// Heat capacity with water in joules per kelvin.
    pub capacity: i64,
    /// Water that boils away in an open boiler, in nanolitres.
    pub content:  i64,
    /// Temperature of the water in the tank.
    pub inlet:    i64,
    /// Delay in ms from the boiler to the sensor in still water.
    pub lag:      i64,
    /// Losses in milliwatts per kelvin.
    pub loss:     i64,
    /// Delay in ms of the metal between the heater and the water.
    pub metal:    i64,
    /// Delay of the sensor itself in ms.
    pub sensor:   i64,
    /// Delay in ms from the boiler to the sensor in moving water.
    pub stirred:  i64,
    /// Power that boils water for each kelvin above [`BOILING`], in watts.
    pub transfer: i64,
}

impl Default for Build {
    fn default() -> Self {
        Self {
            capacity: 270,
            content:  950_000,
            inlet:    ROOM,
            lag:      3_000,
            loss:     240,
            metal:    3_900,
            sensor:   5_500,
            stirred:  3_500,
            transfer: 17,
        }
    }
}

/// Boiler.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Boiler {
    /// Temperature behind the metal.
    behind:  i64,
    /// Temperature.
    body:    i64,
    /// Properties.
    build:   Build,
    /// Present water in nanolitres.
    content: i64,
    /// Time in ms for which the water still moves.
    moving:  u16,
    /// Temperature around the sensor.
    near:    i64,
    /// Temperature of the sensor.
    shown:   i64,
}

impl Boiler {
    /// Get the temperature.
    pub const fn body(&self) -> Temperature { hundredths(self.body) }

    /// Create a boiler of `degrees`.
    pub fn new(build: Build, degrees: u8) -> Self {
        let body = i64::from(degrees).saturating_mul(1_000_000);
        Self { behind: body, body, build, content: build.content, moving: 0, near: body, shown: body }
    }

    /// Get what the converter sums up with `sensor`.
    pub fn reading(&self, sensor: Sensor) -> u16 {
        match sensor {
            Sensor::Detached | Sensor::Good => reading(self.shown),
            Sensor::Loose(percent) => {
                let above = self.shown.saturating_sub(ROOM).saturating_mul(percent.into()).wrapping_div(100);
                reading(ROOM.saturating_add(above))
            },
            Sensor::Open => 0,
            Sensor::Shorted => u16::MAX,
            Sensor::Stuck(raw) => raw.saturating_mul(FINE),
        }
    }

    /// Advance by 1 ms with `watts` and `inflow` in nanolitres. Water boils
    /// only in an open boiler.
    pub fn step(&mut self, watts: i64, inflow: i64, is_open: bool, sensor: Sensor) {
        let above = self.body.saturating_sub(ROOM);
        // Microjoules in this millisecond.
        let lost = above.saturating_mul(self.build.loss).wrapping_div(1_000_000);
        let rise = self.body.saturating_sub(self.build.inlet);
        let warmed = inflow.saturating_mul(WARMING).saturating_mul(rise).wrapping_div(100_000_000);
        self.content = self.content.saturating_add(inflow).min(self.build.content);
        let excess = self.body.saturating_sub(BOILING).max(0);
        let latent = STEAM.saturating_sub(excess.saturating_mul(RELIEF).wrapping_div(1_000_000_000)).max(1);
        let boiled = if is_open {
            let most = excess.saturating_mul(self.build.transfer).wrapping_div(1_000);
            most.min(self.content.saturating_mul(latent))
        } else {
            0
        };
        // nonzero: water needs heat to boil.
        self.content = self.content.saturating_sub(boiled.checked_div(latent).unwrap_or(0));
        let gained = watts.saturating_mul(1_000).saturating_sub(lost).saturating_sub(warmed).saturating_sub(boiled);
        let missing = self.build.content.saturating_sub(self.content).saturating_mul(WATER);
        // nonzero: only a boiler without water has the content 0.
        let lighter = missing.checked_div(self.build.content).unwrap_or(0);
        // nonzero: a boiler has a capacity above that of its water.
        self.body =
            self.body.saturating_add(gained.checked_div(self.build.capacity.saturating_sub(lighter)).unwrap_or(0));
        self.moving = if inflow > 0 { MOVING } else { self.moving.saturating_sub(1) };
        let is_stirred = self.moving > 0 || self.body > STIRRED;
        let lag = if is_stirred { self.build.stirred } else { self.build.lag };
        self.behind = follow(self.behind, self.body, self.build.metal);
        self.near = follow(self.near, self.behind, lag);
        let (source, delay) = if sensor == Sensor::Detached { (ROOM, COOLING) } else { (self.near, self.build.sensor) };
        self.shown = follow(self.shown, source, delay);
    }
}

/// Get what follows `source` with a `delay` in ms after 1 ms.
fn follow(present: i64, source: i64, delay: i64) -> i64 {
    // nonzero: a delay is at least 1.
    present.saturating_add(source.saturating_sub(present).checked_div(delay.max(1)).unwrap_or(0))
}

/// Convert microkelvins.
const fn hundredths(micros: i64) -> Temperature { Temperature::new(micros.wrapping_div(10_000).saturating_cast()) }

/// Get the sum of 16 conversions at `micros`.
fn reading(micros: i64) -> u16 {
    if micros >= LAST_TEMPERATURE {
        let above: u16 = micros.saturating_sub(LAST_TEMPERATURE).wrapping_div(1_000_000).saturating_cast();
        return LAST.saturating_add(above).min(1_000).saturating_mul(FINE);
    }
    let degrees: u8 = micros.wrapping_div(1_000_000).saturating_cast();
    let [low, high] = [degrees, degrees.saturating_add(1)]
        .map(|whole| i64::from(Reading::at(Temperature::from_degrees(whole)).get()).saturating_mul(FINE.into()));
    let share = micros.max(0).wrapping_rem(1_000_000);
    low.saturating_add(high.saturating_sub(low).saturating_mul(share).wrapping_div(1_000_000)).saturating_cast()
}
