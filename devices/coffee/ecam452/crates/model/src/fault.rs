//! Faults that turn loads off.

/// Permanent faults in the order of their numbers in [`Fault::code`].
const PERMANENT: [Fault; 5] =
    [Fault::BoilerSensor, Fault::NoRise, Fault::OverTemperature, Fault::HeaterStuck, Fault::HeaterTime];

/// Fault of the machine. All are latched until the user or the loss of the
/// supply clears them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fault {
    /// The boiler sensor has no plausible or recent reading.
    BoilerSensor,
    /// The upper switch reports pressure too early.
    BrewBlocked,
    /// The brew unit passed the empty stroke without pressure.
    BrewMissing,
    /// The upper switch reports pressure beyond the empty stroke.
    BrewOvershoot,
    /// The brew unit does not move.
    BrewStall,
    /// The brew unit reports both end switches.
    BrewSwitches,
    /// The brew unit took too long.
    BrewTimeout,
    /// The brew unit needed too many movements.
    BrewTries,
    /// The boiler gets hotter although the heater is off.
    HeaterStuck,
    /// The heater was on for too long.
    HeaterTime,
    /// A load was on for longer than its limit.
    LoadTime,
    /// The pump moves no water.
    NoFlow,
    /// The boiler does not get warmer although it is heated.
    NoRise,
    /// The boiler is too hot.
    OverTemperature,
    /// The tank is empty: its level is low and the reserve is used up.
    TankEmpty,
}

impl Fault {
    /// Get the word that keeps a permanent fault over a reset: its number, and
    /// the complement in the upper half.
    #[inline]
    #[must_use = "the code is only computed"]
    pub fn code(self) -> Option<u32> {
        let place = PERMANENT.iter().position(|&known| known == self)?;
        let number: u16 = place.saturating_add(1).saturating_cast();
        Some(u32::from(number) | u32::from(!number).wrapping_shl(16))
    }

    /// Get the permanent fault of a `code`, `None` for any other word.
    #[inline]
    #[must_use = "the fault is only read"]
    pub fn from_code(code: u32) -> Option<Self> { PERMANENT.into_iter().find(|known| known.code() == Some(code)) }

    /// Whether the brew unit has the fault.
    #[inline]
    #[must_use = "the fault is only read"]
    pub const fn is_brew_unit(self) -> bool {
        matches!(
            self,
            Self::BrewBlocked
                | Self::BrewMissing
                | Self::BrewOvershoot
                | Self::BrewStall
                | Self::BrewSwitches
                | Self::BrewTimeout
                | Self::BrewTries
        )
    }

    /// Whether only the loss of the supply clears the fault.
    #[inline]
    #[must_use = "the fault is only read"]
    pub const fn is_permanent(self) -> bool {
        matches!(self, Self::BoilerSensor | Self::NoRise | Self::OverTemperature | Self::HeaterStuck | Self::HeaterTime)
    }
}

#[cfg(test)]
mod tests {
    use super::{Fault, PERMANENT};

    #[test]
    fn only_permanent_faults_have_a_code() {
        for fault in PERMANENT {
            assert!(fault.is_permanent(), "{fault:?}");
            assert_eq!(fault.code().and_then(Fault::from_code), Some(fault), "both ways");
        }
        for fault in [Fault::LoadTime, Fault::NoFlow, Fault::TankEmpty, Fault::BrewStall] {
            assert_eq!(fault.code(), None, "{fault:?} is not kept");
        }
        for word in [0, 1, 5, 6, u32::MAX, 0xFFFE_0002, 0xFFF9_0006] {
            assert_eq!(Fault::from_code(word), None, "{word:#X} is no code");
        }
    }
}
