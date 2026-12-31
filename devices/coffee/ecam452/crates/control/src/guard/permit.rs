//! Permission that expires.

use ecam_model::time::Millis;

/// Time after which a permit is void, in milliseconds, as in the first
/// table of `docs/differences.md`.
const LIFETIME: u32 = 300;

/// Loads other than the heater that may be on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scope {
    /// All.
    All,
    /// Pump and valves, for cold water into a boiler with a broken sensor.
    Cooling,
    /// None.
    Nothing,
    /// Valves, while the machine is open.
    Still,
}

/// Permission of the guard, which only the guard can make.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Permit {
    /// Moment of the check.
    at:     Millis,
    /// Whether the heater may be on.
    heater: bool,
    /// Other loads that may be on.
    scope:  Scope,
}

impl Permit {
    /// Whether only pump and valves may be on, for cold water.
    #[inline]
    #[must_use = "the permit is only read"]
    pub fn cooling(self, now: Millis) -> bool { self.scope == Scope::Cooling && self.is_fresh(now) }

    /// Whether the heater may be on.
    #[inline]
    #[must_use = "the permit is only read"]
    pub fn heater(self, now: Millis) -> bool { self.heater && self.valves(now) && self.scope != Scope::Cooling }

    /// Whether the permit still counts.
    const fn is_fresh(self, now: Millis) -> bool { now.since(self.at) <= LIFETIME }

    /// Whether pump, grinder, valves and brew unit may be on.
    #[inline]
    #[must_use = "the permit is only read"]
    pub fn loads(self, now: Millis) -> bool { self.scope == Scope::All && self.is_fresh(now) }

    /// Create the permit of a check.
    pub(super) const fn new(at: Millis, heater: bool, scope: Scope) -> Self { Self { at, heater, scope } }

    /// Whether the valves may be open.
    #[inline]
    #[must_use = "the permit is only read"]
    pub fn valves(self, now: Millis) -> bool { self.scope != Scope::Nothing && self.is_fresh(now) }
}
