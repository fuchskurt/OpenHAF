//! Tank, pump and flow meter.
//!
//! It is a model for tests. The water between both levels and the volume of a
//! pulse are those of the original firmware, the strength of the pump is
//! assumed.

use ecam_control::rhythm::Rhythm;
use ecam_model::demand::Pattern;

/// Content of a full tank in nanolitres.
const FULL: i64 = 1_200_000_000;
/// Content above which the upper sensor of the tank reports a full one, 710 ml
/// above [`LOW`].
const HIGH: i64 = 1_160_000_000;
/// Content below which the lower sensor of the tank reports little water, more
/// than the 360 ml that the original still takes from it.
const LOW: i64 = 450_000_000;

/// Tank and pump with its flow meter.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Water {
    /// Volume since the last edge of the flow meter in nanolitres.
    counted:  i64,
    /// Level of the flow meter.
    level:    bool,
    /// Error of the flow meter in percent of its volume per pulse.
    scale:    i64,
    /// Flow while the pump is on, in nanolitres per ms.
    strength: i64,
    /// Content of the tank in nanolitres.
    tank:     i64,
    /// Pumped water in nanolitres.
    total:    i64,
}

impl Water {
    /// Move `volume` and count it in the rhythm of `pattern`.
    fn count(&mut self, volume: i64, pattern: Pattern) {
        self.counted = self.counted.saturating_add(volume);
        let edge = pulse(pattern).saturating_mul(self.scale).wrapping_div(200);
        if self.counted >= edge {
            self.counted = self.counted.saturating_sub(edge);
            self.level = !self.level;
        }
    }

    /// Empty the tank.
    pub const fn drain(&mut self) { self.tank = 0; }

    /// Fill the tank.
    pub const fn fill(&mut self) { self.tank = FULL; }

    /// Whether the tank is full.
    pub const fn is_full(&self) -> bool { self.tank >= HIGH }

    /// Whether there is little water in the tank.
    pub const fn is_low(&self) -> bool { self.tank < LOW }

    /// Get the content of the tank in millilitres.
    pub const fn left(&self) -> i64 { self.tank.wrapping_div(1_000_000) }

    /// Get the level of the flow meter.
    pub const fn level(&self) -> bool { self.level }

    /// Create a pump with `strength` in millilitres per 100 s and a flow meter
    /// with `scale` percent of its volume per pulse.
    pub const fn new(strength: i64, scale: i64) -> Self {
        Self { counted: 0, level: false, scale, strength: strength.saturating_mul(10), tank: FULL, total: 0 }
    }

    /// Advance by 1 ms with `share` percent of the free flow and get the flow
    /// in nanolitres.
    pub fn step(&mut self, is_on: bool, pattern: Option<Pattern>, share: i64) -> i64 {
        if !is_on || self.tank <= 0 {
            return 0;
        }
        let volume = self.strength.saturating_mul(share).wrapping_div(100);
        self.tank = self.tank.saturating_sub(volume);
        self.total = self.total.saturating_add(volume);
        self.count(volume, pattern.unwrap_or(Pattern::Full));
        volume
    }

    /// Get the pumped volume in millilitres.
    pub const fn total(&self) -> i64 { self.total.wrapping_div(1_000_000) }
}

/// Get the volume of a pulse in nanolitres, as the original firmware has it.
fn pulse(pattern: Pattern) -> i64 {
    let (pulses, millilitres) = Rhythm::new(pattern, None).pulses;
    // nonzero: the table has no pulse count of 0.
    i64::from(millilitres).saturating_mul(1_000_000).checked_div(pulses.into()).unwrap_or(0)
}
