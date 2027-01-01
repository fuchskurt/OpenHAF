//! Times of the link and of the loader.

/// Time of a clock in µs, which begins anew after 71 min.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Moment(u32);

impl Moment {
    /// Get the time that is this much later.
    #[inline]
    #[must_use = "the time is only calculated"]
    pub const fn after(self, span: Span) -> Self { Self(self.0.wrapping_add(span.0)) }

    /// Get the first of two times.
    #[inline]
    #[must_use = "the time is only chosen"]
    pub const fn earlier(self, other: Self) -> Self { if self.is_reached(other) { self } else { other } }

    /// Whether `now` is at this time or at most 35 min behind it.
    #[inline]
    #[must_use = "the clock is only compared"]
    pub const fn is_reached(self, now: Self) -> bool { !self.0.wrapping_sub(now.0).cast_signed().is_positive() }

    /// Create a time from the count of a clock.
    #[inline]
    #[must_use = "the time is only made"]
    pub const fn new(micros: u32) -> Self { Self(micros) }

    /// Get the number of the running step of a cycle with equal steps.
    #[inline]
    #[must_use = "the step is only calculated"]
    pub fn step(self, length: Span, steps: u32) -> u32 {
        self.0.checked_div(length.0).and_then(|count| count.checked_rem(steps)).unwrap_or_default()
    }
}

/// Length of time in µs, at most 35 min.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Span(u32);

impl Span {
    /// Create a length from µs.
    #[inline]
    #[must_use = "the length is only made"]
    pub const fn micros(count: u32) -> Self { Self(count) }

    /// Create a length from ms.
    #[inline]
    #[must_use = "the length is only made"]
    pub const fn millis(count: u32) -> Self { Self(count.saturating_mul(1_000)) }
}

/// Clock.
pub trait Clock {
    /// Get the time.
    fn now(&mut self) -> Moment;
}

#[cfg(test)]
mod tests {
    use super::{Moment, Span};

    #[test]
    fn a_time_is_reached_across_the_end_of_the_clock() {
        let start = Moment::new(u32::MAX);
        let end = start.after(Span::millis(1));
        assert_eq!(end, Moment::new(999), "the clock begins anew");
        assert!(!end.is_reached(start), "before it");
        assert!(end.is_reached(end), "at it");
        assert!(start.is_reached(end), "behind it");
        assert_eq!(start.earlier(end), start, "first");
        assert_eq!(end.earlier(start), start, "second");
    }

    #[test]
    fn steps_follow_each_other() {
        for (micros, step) in [(0, 0), (249, 0), (250, 1), (999, 3), (1_000, 0)] {
            assert_eq!(Moment::new(micros).step(Span::micros(250), 4), step, "{micros} µs");
        }
        assert_eq!(Moment::new(5).step(Span::micros(0), 0), 0, "no steps");
    }
}
