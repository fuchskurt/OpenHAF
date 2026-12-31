//! Heat-up with full power for the time that the energy takes.

use super::HOTTEST;
use ecam_model::{
    report::Evaporation,
    thermistor::Reading,
    units::{Temperature, Watts},
};

/// Heat that warms the boiler and its water, in millijoules for 0.01 K.
const WET: u32 = 2_550;
/// Heat that warms the boiler without the water that evaporated, in millijoules
/// for 0.01 K.
const DRY: u32 = 3_190;
/// Heat that evaporates the water, in millijoules.
const EVAPORATING: u32 = 6_200_000;
/// Temperature from which the water evaporates.
const BOILING: Temperature = Temperature::from_degrees(105);
/// Target from which there is a heat-up.
const COLDEST: Temperature = Temperature::new(2_201);
/// Rise for steam of a boiler that is already hot, in 0.01 K.
const OVERDRIVE: i32 = 1_000;
/// Percent of the calculated heat that a heat-up for steam gives, because the
/// boiler of a measured machine takes less.
const GIVEN: u32 = 71;

/// Heat in millijoules after which a heat-up waits for the first rise of the
/// sensor, below the 16.8 kJ of the guard.
const BLIND: u32 = 13_500_000;
/// Rise of the sensor in 0.01 K that ends the wait, more than the guard needs.
const SEEN: i32 = 450;
/// Longest wait in milliseconds. A sensor that shows nothing then is a fault
/// for the guard.
const WAIT: u16 = 8_000;

/// Heat-up from its start to its end.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Plan {
    /// Time with power so far in milliseconds.
    elapsed: u16,
    /// Temperature at the end.
    end:     Temperature,
    /// Length in milliseconds.
    length:  u16,
    /// Lowest temperature of the sensor, `None` once it has risen.
    lowest:  Option<Temperature>,
    /// Temperature at the start.
    start:   Temperature,
    /// Time without power in milliseconds.
    waited:  u16,
}

impl Plan {
    /// Add `time` in milliseconds with power.
    pub const fn advance(&mut self, time: u16) { self.elapsed = self.elapsed.saturating_add(time); }

    /// Get the calculated temperature, `None` after the end.
    pub fn at(self) -> Option<Temperature> {
        if self.elapsed >= self.length {
            return None;
        }
        let rise: u32 = self.end.above(self.start).saturating_cast();
        let part = rise.saturating_mul(self.elapsed.into()).checked_div(self.length.into()).unwrap_or(0);
        Some(self.start.saturating_add(part.saturating_cast()))
    }

    /// Get the temperature at the end.
    pub const fn end(self) -> Temperature { self.end }

    /// Create a heat-up with `energy` in millijoules.
    fn new(start: Temperature, end: Temperature, energy: u32, full: Watts) -> Self {
        // A target below the start, or below the coldest one, takes no heat.
        let length = if end > start && end >= COLDEST { energy.checked_div(full.get().into()) } else { None };
        Self {
            elapsed: 0,
            end,
            length: length.unwrap_or(0).saturating_cast(),
            lowest: Some(Temperature::new(i32::MAX)),
            start,
            waited: 0,
        }
    }

    /// Get the temperature that the boiler reached if the whole time is over.
    pub fn reached(self) -> Option<Temperature> {
        (self.elapsed >= self.length && self.start < self.end).then_some(self.end)
    }

    /// Get the rest of the time in milliseconds.
    pub const fn rest(self) -> u16 { self.length.saturating_sub(self.elapsed) }

    /// Heat up for steam from `start` to `target`. A boiler near the target
    /// gets a higher one, which is returned, too.
    pub fn steam(
        start: Temperature,
        target: Reading,
        evaporation: Evaporation,
        full: Watts,
    ) -> (Self, Option<Reading>) {
        let wanted = target.temperature();
        let is_near = wanted < start.saturating_add(OVERDRIVE);
        let end = match (is_near, wanted < start) {
            (true, true) => wanted.saturating_add(OVERDRIVE),
            (true, false) => start.saturating_add(OVERDRIVE),
            (false, _) => wanted,
        }
        .min(HOTTEST);
        let energy = match (evaporation, is_near) {
            // Lost water does not evaporate again.
            (Evaporation::Steam, true) | (Evaporation::Water, _) => heat(start, end, DRY),
            (Evaporation::Steam, false) => heat(start, end, WET),
            (Evaporation::None, _) => {
                EVAPORATING.saturating_add(heat(start, BOILING, WET)).saturating_add(heat(start.max(BOILING), end, DRY))
            },
        };
        let whole = Temperature::new(end.hundredths().wrapping_div(100).saturating_mul(100));
        let given = energy.saturating_mul(GIVEN).wrapping_div(100);
        (Self::new(start, end, given, full), is_near.then(|| Reading::at(whole)))
    }

    /// Whether the heat-up waits because the `shown` temperature has not risen
    /// after much heat of `full` power. `time` in milliseconds has passed since
    /// the last call.
    pub fn waits(&mut self, shown: Temperature, full: Watts, time: u16) -> bool {
        let Some(before) = self.lowest else { return false };
        let lowest = before.min(shown);
        self.lowest = (shown.above(lowest) < SEEN).then_some(lowest);
        let given = u32::from(self.elapsed).saturating_mul(full.get().into());
        let is_blind = self.lowest.is_some() && given >= BLIND && self.waited < WAIT;
        if is_blind {
            self.waited = self.waited.saturating_add(time);
        }
        is_blind
    }

    /// Heat up water from `start` to `target`.
    pub fn water(start: Temperature, target: Temperature, full: Watts) -> Self {
        Self::new(start, target, heat(start, target, WET), full)
    }
}

/// Get the heat in millijoules from `low` to `high` with `each` for 0.01 K.
fn heat(low: Temperature, high: Temperature, each: u32) -> u32 {
    high.above(low).max(0_i32).unsigned_abs().saturating_mul(each)
}
