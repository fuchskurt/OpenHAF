//! Values that outlast a restart.

use crate::settings::{Coasts, Contents, Grindings, Strokes};

/// Number of a parameter in the original firmware.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default, Hash)]
pub struct Parameter(u16);

impl Parameter {
    /// Get the number.
    #[inline]
    #[must_use = "the number is only read"]
    pub const fn get(self) -> u16 { self.0 }

    /// Create from the internal number of the original firmware.
    #[inline]
    #[must_use = "the number is only made"]
    pub const fn new(number: u16) -> Self { Self(number) }
}

/// Change of the values in the EEPROM.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Record {
    /// Add to a counter.
    Add(Parameter, u32),
    /// Clear the bits of a mask in a value.
    ClearBits(Parameter, u32),
    /// Learned coasts of the brew unit.
    Coasts(Coasts),
    /// Learned content of the tank.
    Contents(Contents),
    /// Learned grindings.
    Grindings(Grindings),
    /// Restore the settings of the factory. Counters and learned values stay.
    Restore,
    /// Set a value.
    Set(Parameter, u32),
    /// Set the bits of a mask in a value.
    SetBits(Parameter, u32),
    /// Learned empty strokes of the brew unit, `None` to learn them again.
    Strokes(Option<Strokes>),
}
