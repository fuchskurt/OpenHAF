//! Time since the start in microseconds.

/// Length of time in microseconds, up to 71 minutes.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default, Hash)]
pub struct Span(u32);

impl Span {
    /// No time.
    pub const ZERO: Self = Self(0);

    /// Create from microseconds.
    #[inline]
    #[must_use = "the time is only made"]
    pub const fn from_micros(micros: u32) -> Self { Self(micros) }

    /// Create from milliseconds.
    #[inline]
    #[must_use = "the time is only made"]
    pub const fn from_millis(millis: u32) -> Self { Self(millis.saturating_mul(1_000)) }

    /// Create from seconds.
    #[inline]
    #[must_use = "the time is only made"]
    pub const fn from_secs(secs: u32) -> Self { Self(secs.saturating_mul(1_000_000)) }

    /// Get the microseconds.
    #[inline]
    #[must_use = "the time is only read"]
    pub const fn micros(self) -> u32 { self.0 }

    /// Add `other`, saturating.
    #[inline]
    #[must_use = "the time is only computed"]
    pub const fn saturating_add(self, other: Self) -> Self { Self(self.0.saturating_add(other.0)) }
}

/// Moment in microseconds since the start.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default, Hash)]
pub struct Moment(u64);

impl Moment {
    /// Start.
    pub const START: Self = Self(0);

    /// Get the moment `span` later.
    #[inline]
    #[must_use = "the moment is only computed"]
    pub const fn after(self, span: Span) -> Self { Self(self.0.saturating_add(span.0.saturating_cast())) }

    /// Get the microseconds since the start.
    #[inline]
    #[must_use = "the moment is only read"]
    pub const fn get(self) -> u64 { self.0 }

    /// Create from microseconds since the start.
    #[inline]
    #[must_use = "the moment is only made"]
    pub const fn new(micros: u64) -> Self { Self(micros) }

    /// Get the time since `earlier`, none if it is later.
    #[inline]
    #[must_use = "the time is only computed"]
    pub const fn since(self, earlier: Self) -> Span { Span(self.0.saturating_sub(earlier.0).saturating_cast()) }
}

#[cfg(test)]
mod tests {
    use super::{Moment, Span};

    #[test]
    fn the_clock_does_not_overflow() {
        assert_eq!(Moment::new(u64::MAX).after(Span::from_micros(1)), Moment::new(u64::MAX), "the end stays");
        assert_eq!(Moment::new(5).since(Moment::new(9)), Span::ZERO, "a later moment is no time ago");
        assert_eq!(
            Moment::START.after(Span::from_millis(9)).since(Moment::new(5)).micros(),
            8_995,
            "an earlier one is"
        );
        assert_eq!(Moment::new(u64::MAX).since(Moment::START).micros(), u32::MAX, "a long time ago");
        assert_eq!(Span::from_secs(u32::MAX).saturating_add(Span::from_secs(1)).micros(), u32::MAX, "a long time");
    }
}
