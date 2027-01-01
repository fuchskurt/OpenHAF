//! Supervision of the radio module.

#[cfg(test)] mod tests;

use crate::client::Sign;
use ecam_messages::setting::Radio;
use ecam_model::time::Millis;
use ecam_settings::{id::Id, parameters::Parameters};

/// Time in milliseconds without a packet after which the module is missing. It
/// may load a new firmware for itself meanwhile.
const SILENCE: u32 = 120_000;
/// Time in milliseconds without a packet after which the module is asked for
/// one.
const QUIET: u32 = 60_000;
/// Time in milliseconds for which a module that the settings turn off stays on,
/// also after the start. A module takes a new firmware of its own only after it
/// ran for 60 s, and goes back to the old one if it is turned off before.
const SETTLING: u32 = 90_000;

/// Supervision of the radio module.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[expect(clippy::exhaustive_enums, reason = "there are no other states")]
pub enum Supervisor {
    /// Turned off by the settings since this time, and still on.
    Leaving(Millis),
    /// No packet came for a long time.
    Missing,
    /// Turned off by the settings.
    Off,
    /// On, with the time of the last packet or of the start.
    On(Millis),
}

impl Default for Supervisor {
    #[inline]
    fn default() -> Self { Self::Leaving(Millis::START) }
}

impl Supervisor {
    /// Get the time at which the state ends without a packet.
    #[inline]
    #[must_use = "the time is only read"]
    pub const fn deadline(&self) -> Option<Millis> {
        match *self {
            Self::Leaving(since) => Some(since.after(SETTLING)),
            Self::Missing | Self::Off => None,
            Self::On(last) => Some(last.after(SILENCE)),
        }
    }

    /// Whether the display has to show a fault.
    pub(crate) const fn is_failing(&self) -> bool { matches!(self, Self::Missing) }

    /// Whether the module has to be on, PC13 low.
    #[inline]
    #[must_use = "the state is only read"]
    pub const fn is_on(&self) -> bool { !matches!(self, Self::Off) }

    /// Handle a valid packet.
    pub(crate) const fn receive(&mut self, now: Millis) {
        if matches!(self, Self::Missing | Self::On(_)) {
            *self = Self::On(now);
        }
    }

    /// Whether the module has to give a sign of life.
    pub(crate) const fn sign(&self, now: Millis) -> Sign {
        if matches!(*self, Self::On(last) if now.since(last) >= QUIET) { Sign::Wanted } else { Sign::Known }
    }

    /// Handle the time and the settings.
    pub(crate) fn step(&mut self, now: Millis, parameters: &Parameters) {
        let is_over = self.deadline().is_some_and(|end| now >= end);
        let is_wanted = Radio::from_value(parameters.get(Id::RADIO)) != Radio::Off;
        *self = match (*self, is_wanted) {
            (Self::Leaving(_), false) if is_over => Self::Off,
            (Self::On(_), true) if is_over => Self::Missing,
            (Self::Missing | Self::On(_), false) => Self::Leaving(now),
            (Self::Leaving(_) | Self::Off, true) => Self::On(now),
            (Self::Leaving(_) | Self::Off, false) | (Self::Missing | Self::On(_), true) => *self,
        };
    }
}
