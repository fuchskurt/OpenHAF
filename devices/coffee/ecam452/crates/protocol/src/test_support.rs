//! Packets and states for the tests.

use crate::{
    machine::{Board, Machine},
    packet::Packet,
};
use ecam_model::{
    demand::Demand,
    observation::{Inputs, Observation},
    report::Report,
    view::View,
};

/// State of the machine that a test may change.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Bench {
    /// Raw values of the board.
    pub board:       Board,
    /// What the program asks of the actuators.
    pub demand:      Demand,
    /// Measurements.
    pub observation: Observation,
    /// What the actuators report.
    pub report:      Report,
    /// State for the other boards.
    pub view:        View,
}

impl Bench {
    /// Get the state for the messages.
    pub const fn machine(&self) -> Machine<'_> {
        Machine {
            board:       self.board,
            demand:      &self.demand,
            observation: &self.observation,
            report:      &self.report,
            view:        &self.view,
        }
    }
}

impl Default for Bench {
    fn default() -> Self {
        Self {
            board:       Board { is_supplied: true, ..Board::default() },
            demand:      Demand::default(),
            observation: Observation { inputs: idle(), ..Observation::default() },
            report:      Report::default(),
            view:        View { function: 0x69, step: 3, ..View::default() },
        }
    }
}

/// Get the inputs of a closed machine at rest.
pub fn idle() -> Inputs {
    Inputs {
        codes: [true; 4],
        container: true,
        is_full_sure: true,
        is_low_sure: true,
        pb12: true,
        tank: true,
        ..Inputs::default()
    }
}

/// Get a request of the radio module with the tag 9.
pub fn packet(kind: u8, content: &[u8]) -> Packet {
    let mut request = Packet::new(kind, 9);
    request.add(content);
    request
}
