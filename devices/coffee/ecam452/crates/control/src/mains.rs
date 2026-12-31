//! Half waves, voltage and power of the mains.

use ecam_model::{
    time::Millis,
    units::{Volts, Watts},
};

/// Shortest half wave in µs, above 60 Hz.
const SHORTEST: u32 = 7_601;
/// Longest half wave in µs, below 50 Hz.
const LONGEST: u32 = 11_099;
/// Good half waves in a row after which the mains is trusted.
const TRUSTED: u8 = 16;
/// Most edges of noise within a half wave: one for each of the four triacs,
/// which turn on once in it. A line with more carries no mains.
const NOISE: u8 = 4;
/// Time without a half wave after which triacs are off, in milliseconds: three
/// half waves of 50 Hz.
const INTERRUPTED: u32 = 30;
/// Time without a half wave after which everything is off, in milliseconds: a
/// block of ten half waves for the heater. With the triacs it makes the 0.13 s
/// of `docs/differences.md`.
const LOST: u32 = 100;
/// Resistance of the boiler in milliohms.
const RESISTANCE: u32 = 37_786;

/// Edge of the zero crossing input.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Edge {
    /// Time since the previous edge in µs, also if that was noise.
    pub interval: u32,
    /// Level after the edge.
    pub is_high:  bool,
}

/// Judge of the zero crossings.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct HalfWaves {
    /// Time from the reference to the last edge in µs.
    elapsed:   u32,
    /// Good half waves in a row.
    good:      u8,
    /// Length of the last good half wave in µs.
    length:    u16,
    /// Edges of noise in the current half wave.
    noise:     u8,
    /// Level after the edge that began the current half wave, and its time.
    reference: Option<(bool, Millis)>,
    /// End of the last good half wave.
    valid:     Option<Millis>,
}

impl HalfWaves {
    /// Begin a half wave with `edge`.
    const fn begin(&mut self, now: Millis, edge: Edge) {
        self.elapsed = 0;
        self.noise = 0;
        self.reference = Some((edge.is_high, now));
    }

    /// Get the length of the last half wave in µs while the supply is good.
    #[inline]
    #[must_use = "the length is only read"]
    pub fn half_wave(&self, now: Millis) -> Option<u16> { (self.supply(now) == Supply::Good).then_some(self.length) }

    /// Judge `edge` at `now`. A length in µs means that a trusted half wave
    /// ended and that triacs may be switched for the next one.
    #[inline]
    pub fn judge(&mut self, now: Millis, edge: Edge) -> Option<u16> {
        self.elapsed = self.elapsed.saturating_add(edge.interval);
        let is_current = |&(_, since): &(bool, Millis)| {
            now.since(since) <= INTERRUPTED && self.elapsed <= LONGEST && self.noise <= NOISE
        };
        let Some((level, _)) = self.reference.filter(is_current) else {
            self.good = 0;
            self.begin(now, edge);
            return None;
        };
        // Noise neither ends the half wave nor moves its start.
        if edge.is_high == level || self.elapsed < SHORTEST {
            self.noise = self.noise.saturating_add(1);
            return None;
        }
        self.length = self.elapsed.saturating_cast();
        self.good = self.good.saturating_add(1);
        self.valid = Some(now);
        self.begin(now, edge);
        (self.good >= TRUSTED).then_some(self.length)
    }

    /// Get the state of the supply from the clock alone.
    #[inline]
    #[must_use = "the state is only read"]
    pub fn supply(&self, now: Millis) -> Supply {
        match self.valid.map(|valid| now.since(valid)) {
            Some(0..=INTERRUPTED) if self.good >= TRUSTED => Supply::Good,
            Some(0..=LOST) => Supply::Interrupted,
            Some(_) | None => Supply::Lost,
        }
    }
}

/// State of the supply.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Supply {
    /// Good half waves.
    Good,
    /// No good half wave for 30 ms, or not enough: no triac may be on.
    Interrupted,
    /// No good half wave for 100 ms: no load may be on.
    Lost,
}

/// Get the power of the boiler at `voltage`.
#[inline]
#[must_use = "the power is only computed"]
pub fn boiler_power(voltage: Volts) -> Watts {
    let square = u32::from(voltage.get()).saturating_mul(voltage.get().into());
    Watts::new(square.saturating_mul(1_000).wrapping_div(RESISTANCE).saturating_cast())
}

/// Get the voltage from a reading of the 10-bit converter.
#[inline]
#[must_use = "the voltage is only computed"]
pub fn volts(reading: u16) -> Volts {
    Volts::new(u32::from(reading).saturating_mul(285).saturating_add(2_500).wrapping_shr(10).saturating_cast())
}

#[cfg(test)] mod tests;
