//! What the actuators report to the running program.

use crate::{
    demand::{Direction, Job},
    fault::Fault,
    thermistor::Reading,
    units::{Level, Millilitres, Temperature, Watts},
};

/// Water of the boiler that evaporated since it was filled.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Evaporation {
    /// None.
    #[default]
    None,
    /// The 11 ml of a boiler that was open above 105 °C and made steam above
    /// 120 °C.
    Steam,
    /// The 11 ml of a boiler that was open above 105 °C.
    Water,
}

/// State of the boiler.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Boiler {
    /// Water that evaporated.
    pub evaporation: Evaporation,
    /// Flow in tenths of a millilitre per second while the boiler heats it.
    pub flow:        u8,
    /// Milliseconds until the heat-up ends.
    pub heating:     u16,
    /// Level of the power.
    pub level:       Level,
    /// Power of the heater.
    pub power:       Watts,
    /// Higher target of the last heat-up for steam.
    pub raised:      Option<Reading>,
    /// Mean of the sensor, `None` without a recent and plausible conversion.
    pub reading:     Option<Reading>,
}

/// Water in the tank above its low level.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Tank {
    /// Learned content between the full and the low level.
    pub capacity: Millilitres,
    /// Water until the level is low.
    pub left:     Millilitres,
}

/// Progress of an actuator with its last job.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Progress {
    /// Finished the job.
    Done(Job),
    /// Gave the job up.
    Failed(Job, Fault),
    /// No job yet, or stopped.
    #[default]
    Idle,
    /// Works on the job, or runs out after it.
    Running(Job),
}

impl Progress {
    /// Whether `job` is finished.
    #[inline]
    #[must_use = "the progress is only read"]
    pub fn is_done(self, job: Job) -> bool { self == Self::Done(job) }
}

/// Report of the actuators.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Report {
    /// Boiler temperature.
    pub boiler:    Option<Temperature>,
    /// Progress of the brew unit.
    pub brew:      Progress,
    /// Direction in which the motor of the brew unit is supplied.
    pub direction: Option<Direction>,
    /// Volume of the current or last pump job.
    pub dispensed: Millilitres,
    /// Thickness in encoder edges that the last ground dose should have.
    pub expected:  u8,
    /// Fault that keeps loads off.
    pub fault:     Option<Fault>,
    /// Progress of the grinder.
    pub grinder:   Progress,
    /// State of the boiler.
    pub heater:    Boiler,
    /// Whether the heat-up is finished, or the boiler holds the temperature
    /// within 38 counts of the sensor.
    pub is_ready:  bool,
    /// Position of the brew unit in encoder edges above home, `None` before the
    /// first homing.
    pub position:  Option<u16>,
    /// Pulses of the flow meter in the current or last pump job.
    pub pulses:    u32,
    /// Progress of the pump.
    pub pump:      Progress,
    /// Learned empty stroke of the brew unit in encoder edges.
    pub stroke:    Option<u16>,
    /// Water in the tank.
    pub tank:      Tank,
    /// Thickness of the pressed coffee in encoder edges, `None` if it is not
    /// pressed or the empty stroke is unknown.
    pub thickness: Option<u16>,
}
