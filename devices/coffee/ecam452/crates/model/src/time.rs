//! Time since the start in milliseconds. Moments have 64 bits, spans have 32.

use core::time::Duration;

/// Timestamp in milliseconds since the start, with saturating arithmetic.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default, Hash)]
pub struct Millis(u64);

impl Millis {
    /// Start.
    pub const START: Self = Self(0);

    /// Get the time `millis` later.
    #[inline(never)]
    #[must_use = "the moment is only computed"]
    pub const fn after(self, millis: u32) -> Self { Self(self.0.saturating_add(millis.saturating_cast())) }

    /// Get the milliseconds since the start.
    #[inline]
    #[must_use = "the time is only read"]
    pub const fn get(self) -> u64 { self.0 }

    /// Create a timestamp from milliseconds since the start.
    #[inline]
    #[must_use = "the moment is only computed"]
    pub const fn new(millis: u64) -> Self { Self(millis) }

    /// Get the milliseconds since `earlier`, 0 if it is later and
    /// at most 49 days.
    #[inline(never)]
    #[must_use = "the time is only computed"]
    pub const fn since(self, earlier: Self) -> u32 { self.0.saturating_sub(earlier.0).saturating_cast() }
}

/// Get the whole milliseconds of `time`.
#[inline]
#[must_use = "the time is only read"]
pub const fn millis(time: Duration) -> u32 { time.as_millis().saturating_cast() }

#[cfg(test)]
mod tests {
    use super::{Millis, millis};
    use core::time::Duration;

    #[test]
    fn the_clock_does_not_overflow() {
        assert_eq!(Millis::new(u64::MAX).after(1), Millis::new(u64::MAX), "the end stays");
        assert_eq!(Millis::new(5).since(Millis::new(9)), 0, "a later moment is no time ago");
        assert_eq!(Millis::new(u64::MAX).since(Millis::START), u32::MAX, "a long span saturates");
        assert_eq!(millis(Duration::from_micros(2_999)), 2, "whole milliseconds");
        assert_eq!(millis(Duration::MAX), u32::MAX, "a duration saturates, too");
    }
}
