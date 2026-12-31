//! State of the desk for the remote control.

use crate::{
    command::{Direction, Ticket},
    fault::Fault,
    legs::Legs,
    time::Moment,
    units::{Duty, Height, Level, Milliamperes, Millivolts, Speed, Steps, Temperature},
};

/// What the desk does.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Activity {
    /// It backs off from an obstacle in this direction.
    BackingOff(Direction),
    /// It looks for its reference.
    Homing,
    /// It moves.
    Moving(Direction),
    /// It rests.
    #[default]
    Resting,
    /// It rests, and its sensors are off.
    Sleeping,
}

/// Why a movement did not start.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Refusal {
    /// The desk is at the end of the travel or at the height.
    AtTarget,
    /// The desk has a fault.
    Fault,
    /// The motors or the desk need a rest before they lift again.
    Hot,
    /// The desk is locked.
    Locked,
    /// The desk does not know its height; it needs
    /// [`crate::command::Movement::Home`].
    NoReference,
    /// The sensors have no valid voltage yet.
    NotReady,
    /// The supply is too low.
    Supply,
}

/// How a movement ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    /// It reached its target.
    Arrived,
    /// It was not renewed in time.
    Expired,
    /// A fault stopped it.
    Failed,
    /// It met an obstacle.
    Obstacle,
    /// It did not start.
    Refused(Refusal),
    /// It goes on.
    Running,
    /// A command, the lock or a new movement stopped it.
    Stopped,
    /// The supply or the time of the motors stopped it.
    Withdrawn(Refusal),
}

/// State of the desk for the remote control.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Status {
    /// What the desk does.
    pub activity:  Activity,
    /// Latched fault.
    pub fault:     Option<Fault>,
    /// Height, `None` without a reference.
    pub height:    Option<Height>,
    /// Whether the desk may not lift until it has rested.
    pub is_hot:    bool,
    /// Whether the supply or a motor has slowed down the last movement.
    pub is_slowed: bool,
    /// Last movement.
    pub last:      Option<(Ticket, Outcome)>,
}

/// Measurements for a diagnosis.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Diagnosis {
    /// Time since the start.
    pub at:        Moment,
    /// Duty of each motor.
    pub duties:    Legs<Duty>,
    /// Position of each leg.
    pub positions: Legs<Steps>,
    /// Readings of the converter, `None` while it is off.
    pub readings:  Option<Readings>,
    /// Speed of each leg.
    pub speeds:    Legs<Speed>,
    /// Seconds until the desk may lift, 0 if it may now, `None` if that is not
    /// known.
    pub wait:      Option<u16>,
    /// Seconds of movement in the last 20 minutes.
    pub worked:    u16,
}

/// Readings of the converter.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Readings {
    /// Mean current of each motor.
    pub currents:    Legs<Milliamperes>,
    /// Voltages of the two obstacle sensors.
    pub pressures:   Legs<Level>,
    /// Mean of the supply.
    pub supply:      Millivolts,
    /// Mean of the temperature sensor.
    pub temperature: Temperature,
}

/// Counts over the life of the desk, which outlast a loss of the supply.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Lifetime {
    /// Way in millimetres.
    pub distance:  u32,
    /// Faults.
    pub faults:    u16,
    /// Successful searches for the reference.
    pub homings:   u16,
    /// Movements.
    pub movements: u32,
    /// Obstacles.
    pub obstacles: u16,
    /// Time of the motors in seconds.
    pub worked:    u32,
}

/// Extremes since the start.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Extremes {
    /// Largest distance of both legs in steps.
    pub crooked:     u16,
    /// Highest mean current of each motor.
    pub currents:    Legs<Milliamperes>,
    /// Lowest mean of the supply while the motors were on.
    pub supply:      Option<Millivolts>,
    /// Highest mean of the temperature sensor.
    pub temperature: Temperature,
}

/// Counts of the serial port since the start.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Traffic {
    /// Frames with a wrong checksum, and line errors.
    pub damaged:  u16,
    /// Valid frames.
    pub received: u32,
}

/// Fault with its circumstances.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Incident {
    /// Time since the start in seconds.
    pub at:       u32,
    /// Fault.
    pub fault:    Fault,
    /// Height, `None` without a reference.
    pub height:   Option<Height>,
    /// Readings of the converter.
    pub readings: Readings,
}
