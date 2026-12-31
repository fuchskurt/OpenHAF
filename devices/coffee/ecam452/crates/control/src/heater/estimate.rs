//! Calculated temperature of the boiler, which the sensor shows only later.

use ecam_model::{time::Millis, units::Temperature};

/// Time in milliseconds after which the sensor counts again.
const LIFETIME: u32 = 10_000;
/// The same in the unit of the temperatures' weights.
const WHOLE: i32 = 10_000;
/// Calculated temperature and the end of its time.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Estimate {
    /// Temperature and end, `None` while the sensor counts.
    content: Option<(Temperature, Millis)>,
}

impl Estimate {
    /// Forget the temperature at the end of its time.
    pub fn age(&mut self, now: Millis) { self.content = self.content.filter(|&(_, end)| now < end); }

    /// Correct the temperature within its time.
    pub fn correct(&mut self, calculated: Temperature) {
        self.content = self.content.map(|(_, end)| (calculated, end));
    }

    /// Get the temperature while it counts.
    pub fn get(self, now: Millis) -> Option<Temperature> {
        self.content.filter(|&(_, end)| now < end).map(|(calculated, _)| calculated)
    }

    /// Get the time since the temperature was set in milliseconds.
    pub fn past(self, now: Millis) -> u16 { LIFETIME.saturating_sub(self.rest(now).into()).saturating_cast() }

    /// Get the rest of the time in milliseconds.
    pub fn rest(self, now: Millis) -> u16 { self.content.map_or(0, |(_, end)| end.since(now)).saturating_cast() }

    /// Set the temperature.
    pub const fn set(&mut self, now: Millis, calculated: Temperature) {
        self.content = Some((calculated, now.after(LIFETIME)));
    }

    /// Get the temperature from which the boiler heats up: from the calculated
    /// to the `shown` one with the time.
    pub fn start(self, now: Millis, shown: Temperature) -> Temperature {
        let Some(calculated) = self.get(now) else { return shown };
        let rest = i32::from(self.rest(now));
        let past = WHOLE.saturating_sub(rest);
        // The original drops the lowest six bits.
        let [old, new] = [calculated, shown].map(|value| value.hundredths().wrapping_shr(6));
        let sum = old.saturating_mul(rest).saturating_add(new.saturating_mul(past));
        Temperature::new(sum.wrapping_div(WHOLE).saturating_mul(64))
    }
}
