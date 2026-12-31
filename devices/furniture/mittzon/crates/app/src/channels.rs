//! Channels and shared state of the tasks.

pub mod liveness;
pub mod port;
pub mod wiring;

use deskshift_model::{
    command::Command,
    observation::{Diagnosis, Extremes, Incident, Lifetime},
};
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, channel::Channel};

/// Queue of commands.
pub type Commands = Channel<CriticalSectionRawMutex, Command, 4>;

/// Measurements and counts for the remote control.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Report {
    /// Measurements.
    pub diagnosis: Diagnosis,
    /// Extremes since the start.
    pub extremes:  Extremes,
    /// Last fault.
    pub incident:  Option<Incident>,
    /// Counts over the life of the desk.
    pub lifetime:  Lifetime,
}
