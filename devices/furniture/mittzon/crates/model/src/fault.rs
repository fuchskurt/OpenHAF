//! Faults that stop the desk.

use crate::legs::Leg;

/// Fault of the desk, latched until the user acknowledges it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fault {
    /// Both motors together take too much current.
    CombinedCurrent,
    /// The converter stands still.
    Converter,
    /// The legs are too far apart.
    Crooked,
    /// The reference was not found in time.
    HomingTime,
    /// The processor was too late for the motors, whose timer turned them off.
    Lapse,
    /// A motor takes too much current.
    Overcurrent(Leg),
    /// The step count of a leg is no longer reliable.
    Position(Leg),
    /// The Hall sensors of a leg have no valid voltage.
    Sensor(Leg),
    /// A leg is faster than its motor may turn.
    Speed(Leg),
    /// A leg does not move although its motor is on.
    Stall(Leg),
    /// The flash does not take the position.
    Storage,
    /// A leg moves against its motor.
    WrongWay(Leg),
}

impl Fault {
    /// Whether the position is no longer reliable, so that the desk needs its
    /// reference again.
    #[inline]
    #[must_use = "the fault is only read"]
    pub const fn spoils_position(self) -> bool {
        match self {
            Self::Crooked
            | Self::Converter
            | Self::Position(_)
            | Self::Sensor(_)
            | Self::Speed(_)
            | Self::Stall(_)
            | Self::WrongWay(_) => true,
            Self::CombinedCurrent | Self::HomingTime | Self::Lapse | Self::Overcurrent(_) | Self::Storage => false,
        }
    }
}
