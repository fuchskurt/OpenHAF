//! Supervision of the radio module.

#[cfg(test)] mod tests;

use ecam_model::time::Millis;
use ecam_settings::parameters::Parameters;

/// Time in milliseconds without a packet after which the module is missing. It
/// may load a new firmware for itself meanwhile.
const SILENCE: u32 = 120_000;

/// Supervision of the radio module.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[expect(clippy::exhaustive_enums, reason = "there are no other states")]
pub enum Supervisor {
    /// No packet came for a long time.
    Missing,
    /// Turned off by the settings.
    #[default]
    Off,
    /// On, with the time of the last packet or of the start.
    On(Millis),
}

impl Supervisor {
    /// Get the time at which the state ends without a packet.
    #[inline]
    #[must_use = "the time is only read"]
    pub const fn deadline(&self) -> Option<Millis> {
        match *self {
            Self::Missing | Self::Off => None,
            Self::On(last) => Some(last.after(SILENCE)),
        }
    }

    /// Whether the control board has to show a fault.
    pub(crate) const fn is_failing(&self) -> bool { matches!(self, Self::Missing) }

    /// Whether the module has to be on, PC13 low.
    #[inline]
    #[must_use = "the state is only read"]
    pub const fn is_on(&self) -> bool { !matches!(self, Self::Off) }

    /// Handle a valid packet.
    pub(crate) const fn receive(&mut self, now: Millis) {
        if self.is_on() {
            *self = Self::On(now);
        }
    }

    /// Handle the time and the settings.
    pub(crate) fn step(&mut self, now: Millis, parameters: &Parameters) {
        if !parameters.settings().is_wireless {
            *self = Self::Off;
            return;
        }
        let is_over = self.deadline().is_some_and(|end| now >= end);
        if *self == Self::Off {
            *self = Self::On(now);
        } else if is_over {
            *self = Self::Missing;
        } else {
            // The time goes on.
        }
    }
}
