//! Way of a leg in the last 100 ms.

use deskshift_model::{
    time::{Moment, Span},
    units::Steps,
};

/// Interval of the positions.
const SAMPLE: Span = Span::from_millis(10);

/// Positions in the window.
const SAMPLES: usize = 10;

/// Time that the window covers.
pub const LENGTH: Span = Span::from_millis(100);

/// Last positions of a leg.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Window {
    /// Positions, the newest first.
    places: [Option<Steps>; SAMPLES],
    /// Time of the newest position.
    taken:  Moment,
}

impl Window {
    /// Take a `position`, and get the way of the last 100 ms once in 10 ms,
    /// `None` until the window is full.
    #[inline]
    pub fn add(&mut self, now: Moment, position: Steps) -> Option<u32> {
        if now.since(self.taken) < SAMPLE {
            return None;
        }
        self.taken = now;
        let [.., oldest] = self.places;
        self.places.rotate_right(1);
        let [ref mut newest, ..] = self.places;
        *newest = Some(position);
        Some(position.apart(oldest?))
    }

    /// Create an empty window.
    #[inline]
    #[must_use = "the window is only made"]
    pub const fn new(now: Moment) -> Self { Self { places: [None; SAMPLES], taken: now } }

    /// Get the way of the last 90 ms, `None` until the window is full. It is a
    /// part of any window of 100 ms that ends within the next 10 ms.
    pub fn recent(&self) -> Option<u32> {
        let [newest, .., oldest] = self.places;
        Some(newest?.apart(oldest?))
    }
}
