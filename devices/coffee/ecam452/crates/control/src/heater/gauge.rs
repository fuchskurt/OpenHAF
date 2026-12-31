//! Flow while the boiler heats water, from the filtered pulses.

use crate::rhythm::Rhythm;
use ecam_model::time::Millis;

/// Samples of the mean.
const SAMPLES: usize = 10;
/// Interval of the samples in milliseconds while the pump works without a pause
/// or rests.
const SHORT: u32 = 10;
/// Interval of the samples for a period below [`SLOW`].
const MIDDLE: u32 = 100;
/// Interval of the samples for longer periods.
const LONG: u32 = 600;
/// Shortest period with the longest interval in half waves.
const SLOW: u16 = 200;

/// Mean of the flow.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Gauge {
    /// Samples since the start, at most [`SAMPLES`].
    count:   usize,
    /// Whether the samples are those of the first 5 ms.
    is_new:  bool,
    /// Last flow in tenths of a millilitre per second.
    last:    u8,
    /// Time of the next sample.
    next:    Millis,
    /// Pulses in 10 s, the newest first.
    samples: [u8; SAMPLES],
}

impl Gauge {
    /// Forget the samples at the start of the flow.
    pub const fn clear(&mut self) {
        self.count = 0;
        self.is_new = true;
        self.last = 0;
    }

    /// Forget the first sample after its use, as the original does for 5 ms,
    /// and get whether there was one.
    pub const fn drop_first(&mut self) -> bool {
        let is_first = self.is_new;
        if is_first {
            self.clear();
            self.is_new = false;
        }
        is_first
    }

    /// Get the flow in tenths of a millilitre per second. `rate` has the pulses
    /// in 10 s.
    pub fn flow(&mut self, now: Millis, rhythm: Option<Rhythm>, rate: u16) -> u8 {
        if now >= self.next {
            self.next = now.after(interval(rhythm));
            self.samples.rotate_right(1);
            let [ref mut newest, ..] = self.samples;
            // The original keeps the low byte.
            let [low, _] = rate.to_le_bytes();
            *newest = low;
            self.count = self.count.saturating_add(1).min(SAMPLES);
        }
        let sum = self.samples.iter().take(self.count).fold(0_u32, |sum, &sample| sum.saturating_add(sample.into()));
        let mean = sum.checked_div(self.count.saturating_cast()).unwrap_or(0);
        self.last = rhythm.map_or(0, |running| running.volume(mean).get().saturating_cast());
        self.last
    }

    /// Get the last flow.
    pub const fn last(&self) -> u8 { self.last }
}

/// Get the time between two samples in milliseconds.
const fn interval(rhythm: Option<Rhythm>) -> u32 {
    match rhythm {
        Some(running) if !running.is_continuous() => {
            if running.period < SLOW {
                MIDDLE
            } else {
                LONG
            }
        },
        Some(_) | None => SHORT,
    }
}
