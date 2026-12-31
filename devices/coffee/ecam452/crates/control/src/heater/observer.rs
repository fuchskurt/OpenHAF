//! Temperature of the boiler behind its slow sensor, from a model of both that
//! follows the sensor.

use crate::units::scaled;
use ecam_model::{time::Millis, units::Temperature};

/// Interval of the model in milliseconds.
const TICK: u32 = 100;
/// Longest gap in the measurements in milliseconds after which the model begins
/// anew.
const GAP: u32 = 1_000;
/// Heat that warms the boiler and its water by 1 K, in joules.
const CAPACITY: i32 = 255;
/// Losses in milliwatts per kelvin.
const LOSS: i32 = 240;
/// Temperature of the room and of the water in the tank in 0.001 K.
const ROOM: i32 = 23_000;
/// Delay of the sensor in milliseconds, and that of the water around it while
/// it moves.
const DELAY: i32 = 4_700;
/// Delay of still water in milliseconds.
const STILL: i32 = 7_500;
/// Temperature in 0.001 K from which boiling moves the water.
const STIRRED: i32 = 121_000;
/// Corrections of boiler, water and sensor for each error of the sensor, in
/// 0.01 per second.
const GAINS: [i32; 3] = [42, 36, 23];
/// Change of the unknown heat in milliwatts for an error of 0.001 K, in 0.1 per
/// second.
const LEARNING: i32 = 96;
/// Most unknown heat in milliwatts: tolerances of heater and flow meter, and
/// cold water in the tank.
const MOST: i32 = 300_000;

/// What the boiler gets and gives since the last step.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Input {
    /// Whether water flows.
    pub is_flowing: bool,
    /// Power of the heater in watts.
    pub power:      i32,
    /// Temperature of the sensor.
    pub shown:      Temperature,
    /// Water in microlitres.
    pub water:      i32,
}

/// Temperatures in 0.001 K above 0 °C.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct State {
    /// Boiler.
    body:   i32,
    /// Heat since the last tick in millijoules.
    energy: i32,
    /// Heat that the model does not know, in milliwatts.
    extra:  i32,
    /// Water around the sensor.
    near:   i32,
    /// Sensor.
    shown:  i32,
    /// Last tick.
    since:  Millis,
}

impl State {
    /// Create for a boiler in balance with its sensor.
    const fn new(now: Millis, shown: Temperature) -> Self {
        let level = shown.hundredths().saturating_mul(10);
        Self { body: level, energy: 0, extra: 0, near: level, shown: level, since: now }
    }

    /// Advance by `time` in milliseconds.
    fn tick(&mut self, time: i32, input: &Input) {
        let lost = scaled(scaled(self.body.saturating_sub(ROOM), time, 1_000), LOSS, 1_000);
        let gained = self.energy.saturating_sub(lost).saturating_add(scaled(self.extra, time, 1_000));
        self.energy = 0_i32;
        self.body = self.body.saturating_add(gained.wrapping_div(CAPACITY));
        let delay = if input.is_flowing || self.body > STIRRED { DELAY } else { STILL };
        // nonzero: both delays are constants.
        self.near = self.near.saturating_add(scaled(self.body.saturating_sub(self.near), time, delay));
        self.shown = self.shown.saturating_add(scaled(self.near.saturating_sub(self.shown), time, DELAY));
        let error = scaled(input.shown.hundredths().saturating_mul(10).saturating_sub(self.shown), time, 1_000);
        for (value, gain) in [&mut self.body, &mut self.near, &mut self.shown].into_iter().zip(GAINS) {
            *value = value.saturating_add(scaled(error, gain, 100));
        }
        let learned = self.extra.saturating_add(scaled(error, LEARNING, 10));
        self.extra = if input.is_flowing { learned.clamp(0_i32.saturating_sub(MOST), MOST) } else { 0_i32 };
    }
}

/// Observer of the boiler.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Observer {
    /// Last step.
    last:  Millis,
    /// Model, `None` before the first measurement.
    state: Option<State>,
}

impl Observer {
    /// Get the temperature of the boiler, `shown` before the first measurement.
    pub fn body(&self, shown: Temperature) -> Temperature {
        self.state.map_or(shown, |state| Temperature::new(state.body.wrapping_div(10)))
    }

    /// Get the heat in watts that the boiler gets beside that of the heater,
    /// negative for more losses than known.
    pub fn extra(&self) -> i32 { self.state.map_or(0, |state| state.extra.wrapping_div(1_000)) }

    /// Begin with a boiler of `body` whose sensor still has the temperature
    /// `shown`.
    pub const fn start(&mut self, now: Millis, body: Temperature, shown: Temperature) {
        let mut state = State::new(now, shown);
        state.body = body.hundredths().saturating_mul(10);
        self.last = now;
        self.state = Some(state);
    }

    /// Follow the boiler until `now`.
    pub fn step(&mut self, now: Millis, input: &Input) {
        let passed = now.since(self.last);
        self.last = now;
        let state = match self.state {
            Some(ref mut state) if passed < GAP => state,
            _ => self.state.insert(State::new(now, input.shown)),
        };
        // 4.19 J for 1 ml and 1 K.
        let cooled = scaled(scaled(state.body.saturating_sub(ROOM), input.water, 1_000), 419, 100);
        let heated = scaled(input.power, passed.saturating_cast(), 1);
        state.energy = state.energy.saturating_add(heated).saturating_sub(cooled);
        let time = now.since(state.since);
        if time >= TICK {
            state.since = now;
            state.tick(time.saturating_cast(), input);
        }
    }
}
