//! Connections between the tasks, see `docs/architecture.md`.

use crate::{
    channels::{Commands, Report, liveness::Counts, port::State},
    tasks::{guard, keeper, lift, remote, supervisor},
};
use deskshift_control::{
    desk::{Experience, Note},
    guard::{Evidence, permit::Permit},
};
use deskshift_model::{fault::Fault, observation::Status, settings::Settings};
use embassy_sync::channel::Channel;

/// States and queues between the tasks.
#[derive(Debug)]
pub struct Wires {
    /// Number of acknowledged faults.
    acknowledged: State<u32>,
    /// Commands of the remote control.
    commands:     Commands,
    /// Round counters.
    counts:       Counts,
    /// Outputs and measurement of a frame, `None` while the desk sleeps.
    evidence:     State<Option<Evidence>>,
    /// What the desk has learned.
    experience:   State<Experience>,
    /// Latched fault.
    fault:        State<Option<Fault>>,
    /// Note for the flash.
    note:         State<Note>,
    /// Permission of the guard.
    permit:       State<Permit>,
    /// Measurements and counts.
    report:       State<Report>,
    /// Settings.
    settings:     State<Settings>,
    /// State of the desk.
    status:       State<Status>,
    /// Number of the note that the flash holds.
    stored:       State<u32>,
}

impl Wires {
    /// Create empty channels.
    #[inline]
    #[must_use = "the channels are only made"]
    pub const fn new() -> Self {
        Self {
            acknowledged: State::new(),
            commands:     Channel::new(),
            counts:       Counts::new(),
            evidence:     State::new(),
            fault:        State::new(),
            experience:   State::new(),
            note:         State::new(),
            permit:       State::new(),
            report:       State::new(),
            settings:     State::new(),
            status:       State::new(),
            stored:       State::new(),
        }
    }
}

impl Default for Wires {
    #[inline]
    fn default() -> Self { Self::new() }
}

/// Channels of the tasks.
#[derive(Debug)]
pub struct Ports {
    /// Guard task.
    pub guard:      guard::Ports,
    /// Task of the flash.
    pub keeper:     keeper::Ports,
    /// Lift task.
    pub lift:       lift::Ports,
    /// Task of the remote control.
    pub remote:     remote::Ports,
    /// Supervisor task.
    pub supervisor: supervisor::Ports,
}

/// Connect the tasks.
#[inline]
#[must_use = "without the ports the tasks cannot run"]
pub fn connect(wires: &'static mut Wires) -> Option<Ports> {
    let (acknowledged, [guard_acknowledged]) = wires.acknowledged.split()?;
    let (evidence, [guard_evidence]) = wires.evidence.split()?;
    let (fault, [lift_fault]) = wires.fault.split()?;
    let (experience, [keeper_experience]) = wires.experience.split()?;
    let (note, [keeper_note]) = wires.note.split()?;
    let (permit, [lift_permit]) = wires.permit.split()?;
    let (report, [remote_report]) = wires.report.split()?;
    let (settings, [keeper_settings]) = wires.settings.split()?;
    let (status, [remote_status]) = wires.status.split()?;
    let (stored, [lift_stored]) = wires.stored.split()?;
    let (signs, rounds) = wires.counts.ends();
    let commands = &wires.commands;

    Some(Ports {
        guard:      guard::Ports {
            acknowledged: guard_acknowledged,
            evidence: guard_evidence,
            fault,
            permit,
            sign: signs.guard,
        },
        keeper:     keeper::Ports {
            experience: keeper_experience,
            note: keeper_note,
            settings: keeper_settings,
            stored,
        },
        lift:       lift::Ports {
            acknowledged,
            commands,
            evidence,
            fault: lift_fault,
            experience,
            note,
            permit: lift_permit,
            report,
            sign: signs.lift,
            status,
            stored: lift_stored,
        },
        remote:     remote::Ports { commands, report: remote_report, settings, status: remote_status },
        supervisor: supervisor::Ports { rounds },
    })
}

#[cfg(test)]
mod tests {
    use super::{Wires, connect};
    use alloc::boxed::Box;

    #[test]
    fn there_is_a_place_for_each_reader() {
        assert!(connect(Box::leak(Box::new(Wires::new()))).is_some(), "all ports are there");
    }
}
