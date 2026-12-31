//! Permission that expires.

use deskshift_model::{
    command::Direction,
    time::{Moment, Span},
};

/// Time after which a permit is void: several frames of the converter.
const LIFETIME: Span = Span::from_millis(5);

/// Permission of the guard, which only the guard can make.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Permit {
    /// Moment of the check.
    at:   Moment,
    /// Whether the desk may move down.
    down: bool,
    /// Whether the desk may move up.
    up:   bool,
}

impl Permit {
    /// Whether the motors may be on in `direction`.
    #[inline]
    #[must_use = "the permit is only read"]
    pub fn allows(&self, now: Moment, direction: Direction) -> bool {
        let has_way = match direction {
            Direction::Down => self.down,
            Direction::Up => self.up,
        };
        has_way && self.is_fresh(now)
    }

    /// Whether the permit still counts.
    #[inline]
    #[must_use = "the permit is only read"]
    pub fn is_fresh(&self, now: Moment) -> bool { now.since(self.at) <= LIFETIME }

    /// Create the permit of a check.
    pub(super) const fn new(at: Moment, down: bool, up: bool) -> Self { Self { at, down, up } }
}
