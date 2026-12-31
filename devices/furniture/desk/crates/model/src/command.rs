//! What the user asks of the desk.

use crate::{settings::Settings, time::Span, units::Height};

/// Time for which a movement goes on after its start or its last renewal.
pub const LEASE: Span = Span::from_millis(500);

/// Direction of the tabletop.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Direction {
    /// Towards the floor.
    Down,
    /// Away from the floor.
    Up,
}

impl Direction {
    /// Get the other direction.
    #[inline]
    #[must_use = "the direction is only computed"]
    pub const fn opposite(self) -> Self {
        match self {
            Self::Down => Self::Up,
            Self::Up => Self::Down,
        }
    }
}

/// Number of a movement. Only its owner knows it and can keep it going.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub struct Ticket(u16);

impl Ticket {
    /// Get the number.
    #[inline]
    #[must_use = "the number is only read"]
    pub const fn get(self) -> u16 { self.0 }

    /// Create from a number.
    #[inline]
    #[must_use = "the number is only made"]
    pub const fn new(number: u16) -> Self { Self(number) }

    /// Get the number of the next movement.
    #[inline]
    #[must_use = "the number is only made"]
    pub const fn next(self) -> Self { Self(self.0.wrapping_add(1)) }
}

/// Movement of the desk.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Movement {
    /// Move to a height and stop there.
    Go(Height),
    /// Find the reference at the lower end of the legs.
    Home,
    /// Move by a way in 0.1 mm, upwards if it is positive.
    Shift(i16),
    /// Move to the end of the travel.
    Toward(Direction),
}

/// Command of the remote control.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Command {
    /// Stop and clear the fault.
    Acknowledge,
    /// Take new settings.
    Configure(Settings),
    /// Forget all that the desk has learned from its ways.
    ForgetLessons,
    /// Forget the time of the motors in the last 20 minutes.
    ForgetTime,
    /// Keep the movement with this number going.
    Renew(Ticket),
    /// Start the firmware again as soon as the desk rests and its position is
    /// stored.
    Restart,
    /// Start a movement, which goes on only while it is renewed.
    Start(Ticket, Movement),
    /// Stop.
    Stop,
    /// Forget the position, all counts and all that the desk has learned, only
    /// at rest.
    Wipe,
}
