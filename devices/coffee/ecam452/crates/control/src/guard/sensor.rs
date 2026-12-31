//! Limits for the reading of the boiler sensor.

use super::Evidence;
use ecam_model::{
    demand::Heat,
    fault::Fault,
    thermistor::Reading,
    time::Millis,
    units::{Level, Temperature},
};

/// Lowest reading of a connected sensor.
const LOWEST: Reading = Reading::new(15);
/// Highest reading of a working sensor.
const HIGHEST: Reading = Reading::new(1_004);
/// Reading at 0 °C, where the table begins. Colder boilers get no heat.
const FROZEN: Reading = Reading::new(30);
/// Reading at 136 °C, too hot for water.
const HOT: Reading = Reading::new(817);
/// Reading at 160 °C, too hot for steam.
const HOTTEST: Reading = Reading::new(895);
/// Bad samples in a row that make a fault: 0.15 s of the 0.3 s that
/// `docs/differences.md` allows. The original takes the mean of ten.
const SAMPLES: u8 = 3;
/// Longest time without a sample in milliseconds: four samples, so that the
/// loads are off within the same 0.3 s.
const SILENCE: u32 = 200;
/// Longest time in milliseconds that the controller may ask for power above
/// [`HOT`]. As long the original heats after the last pulse of the flow meter.
const INSISTENCE: u32 = 5_000;

/// Checks of the sensor and of the highest temperatures.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Sensor {
    /// Samples in a row above [`HOTTEST`].
    hot:     u8,
    /// Start of a demand for power above [`HOT`].
    insists: Option<Millis>,
    /// Samples in a row outside of the range of the sensor.
    invalid: u8,
    /// Last sample.
    reading: Option<Reading>,
    /// Time of the last sample, or of the first check without one.
    since:   Option<Millis>,
}

impl Sensor {
    /// Whether the last sample allows `heat`.
    pub fn allows(&self, heat: Heat) -> bool {
        let limit = match heat {
            Heat::Off => return false,
            Heat::Flow(_) | Heat::HeatUp(_) | Heat::Hold(_) | Heat::Wet(_) => HOT,
            Heat::Steam(_) | Heat::SteamUp(_) => HOTTEST,
        };
        self.reading.is_some_and(|reading| (FROZEN..limit).contains(&reading))
    }

    /// Check the last sample.
    pub fn check(&mut self, now: Millis, seen: &Evidence) -> Option<Fault> {
        if let Some(sample) = seen.boiler.filter(|sample| self.reading.is_none() || self.since != Some(sample.at)) {
            self.since = Some(sample.at);
            self.reading = Some(sample.reading);
            let is_valid = (LOWEST..=HIGHEST).contains(&sample.reading);
            self.invalid = if is_valid { 0 } else { self.invalid.saturating_add(1) };
            let is_hot = is_valid && sample.reading >= HOTTEST;
            self.hot = if is_hot { self.hot.saturating_add(1) } else { 0 };
        }
        if now.since(*self.since.get_or_insert(now)) > SILENCE || self.invalid >= SAMPLES {
            return Some(Fault::BoilerSensor);
        }
        let is_water = !seen.heat.is_steam();
        let is_insisting = is_water && seen.level > Level::OFF && self.reading.is_some_and(|reading| reading >= HOT);
        let insists = is_insisting.then(|| self.insists.unwrap_or(now));
        self.insists = insists;
        let is_stubborn = insists.is_some_and(|since| now.since(since) >= INSISTENCE);
        (self.hot >= SAMPLES || is_stubborn).then_some(Fault::OverTemperature)
    }

    /// Get the temperature of the last sample, `None` for a bad one.
    pub fn temperature(&self) -> Option<Temperature> {
        self.reading.filter(|reading| (LOWEST..=HIGHEST).contains(reading)).map(Reading::temperature)
    }
}
