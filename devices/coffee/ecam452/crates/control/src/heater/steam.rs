//! Temperature of the boiler behind its slow sensor while it makes steam.

use crate::units::scaled;
use ecam_model::{time::Millis, units::Temperature};

/// Interval of the model in milliseconds.
const TICK: u32 = 100;
/// Heat that warms the boiler by 1 K, in joules.
const CAPACITY: i32 = 290;
/// Losses in milliwatts per kelvin.
const LOSS: i32 = 200;
/// Temperature of the room in 0.001 K.
const ROOM: i32 = 23_000;
/// Temperature of the water in the tank in 0.001 K.
const INLET: i32 = 21_000;
/// Temperature in 0.001 K from which water boils.
const BOILING: i32 = 100_000;
/// Power that boils water for each kelvin above [`BOILING`], in watts.
const TRANSFER: i32 = 17;
/// Water of the steam in microlitres per second, as weighed. The flow meter
/// misses a third of it.
const FLOW: i32 = 340;
/// Delay of each of the three stages of the sensor in milliseconds.
const DELAY: i32 = 3_700;
/// Correction of the boiler for an error of the sensor, in 0.01 per second.
const GAIN: i32 = 120;
/// Change of the unknown heat in milliwatts for an error of 0.001 K, in 0.1 per
/// second.
const LEARNING: i32 = 190;
/// Most unknown heat in milliwatts.
const MOST: i32 = 400_000;

/// Power for each kelvin between target and boiler in watts.
const STEEP: i32 = 80;
/// Most power in watts beyond what the steam should take. A sensor that shows
/// too little cannot ask for more.
const MORE: i32 = 120;
/// The same in the first [`FIRST`] milliseconds of the steam.
const MORE_AT_FIRST: i32 = 300;
/// Time in which a boiler that is too cold gets more.
const FIRST: u32 = 12_000;

/// What the boiler gets.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Input {
    /// Whether water flows.
    pub is_flowing: bool,
    /// Power of the heater in watts.
    pub power:      i32,
    /// Temperature of the sensor.
    pub shown:      Temperature,
}

/// Observer with temperatures in 0.001 K above 0 °C.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct SteamObserver {
    /// Boiler.
    body:   i32,
    /// Heat that the model does not know, in milliwatts.
    extra:  i32,
    /// Last tick, `None` before the start.
    since:  Option<Millis>,
    /// Stages of the sensor.
    stages: [i32; 3],
}

impl SteamObserver {
    /// Get the temperature of the boiler.
    pub const fn body(&self) -> Temperature { Temperature::new(self.body.wrapping_div(10)) }

    /// Get the power in watts that brings the boiler to `target` and keeps it
    /// there, `age` milliseconds after the start of the steam.
    pub fn power(&self, target: Temperature, age: u32) -> i32 {
        let level = target.hundredths().saturating_mul(10);
        let lost = scaled(level.saturating_sub(ROOM), LOSS, 1_000);
        let needed = taken(level, true).saturating_add(lost).wrapping_div(1_000);
        let unknown = self.extra.wrapping_div(1_000);
        let most = if age < FIRST { MORE_AT_FIRST } else { MORE };
        needed.saturating_add(scaled(target.above(self.body()), STEEP, 100).saturating_sub(unknown).min(most))
    }

    /// Begin with a boiler of `body` whose sensor shows `shown`.
    pub const fn start(&mut self, now: Millis, body: Temperature, shown: Temperature) {
        let [low, high] = [shown.hundredths().saturating_mul(10), body.hundredths().saturating_mul(10)];
        *self = Self { body: high, extra: 0, since: Some(now), stages: [low; 3] };
    }

    /// Follow the boiler until `now`.
    pub fn step(&mut self, now: Millis, input: &Input) {
        let Some(since) = self.since else { return };
        let passed = now.since(since);
        if passed < TICK {
            return;
        }
        self.since = Some(now);
        let time: i32 = passed.min(1_000).saturating_cast();
        let lost = scaled(self.body.saturating_sub(ROOM), LOSS, 1_000);
        let gained = input
            .power
            .saturating_mul(1_000)
            .saturating_sub(lost)
            .saturating_sub(taken(self.body, input.is_flowing))
            .saturating_add(self.extra);
        self.body = self.body.saturating_add(scaled(gained.wrapping_div(CAPACITY), time, 1_000));
        let mut source = self.body;
        for stage in &mut self.stages {
            *stage = stage.saturating_add(scaled(source.saturating_sub(*stage), time, DELAY));
            source = *stage;
        }
        let error = scaled(input.shown.hundredths().saturating_mul(10).saturating_sub(source), time, 1_000);
        let [ref mut first, ref mut second, _] = self.stages;
        for (value, share) in [(&mut self.body, 100_i32), (first, 90_i32), (second, 80_i32)] {
            *value = value.saturating_add(scaled(scaled(error, GAIN, 100), share, 100));
        }
        if input.is_flowing {
            self.extra = self.extra.saturating_add(scaled(error, LEARNING, 10)).clamp(0_i32.saturating_sub(MOST), MOST);
        }
    }
}

/// Get the heat in milliwatts that water and steam take at `body`.
fn taken(body: i32, is_flowing: bool) -> i32 {
    let boiled = body.saturating_sub(BOILING).max(0_i32).saturating_mul(TRANSFER);
    // 4.19 J for 1 ml and 1 K.
    let warmed = if is_flowing { scaled(scaled(body.saturating_sub(INLET), FLOW, 1_000), 419, 100) } else { 0_i32 };
    boiled.saturating_add(warmed)
}
