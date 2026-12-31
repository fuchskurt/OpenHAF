//! Coordination of the program with the EEPROM writer.

use super::{Session, State};
use crate::{
    phase::Codes,
    steps::{Step, descale::Descale, empty::Empty, fill::Fill},
};
use ecam_model::settings::Storage;

/// A descaling also needs the marker in the settings returned by the
/// writer.
pub(super) fn stored(session: &Session) -> bool {
    if session.settings.storage != Storage::Stored || !session.memory.ledger.is_empty() {
        return false;
    }
    let State::Running(running) = session.state else { return true };
    let step = running.step();
    if matches!(step, Step::Descale(Descale::Start | Descale::Resume)) {
        return session.settings.is_descaling;
    }
    !matches!(step, Step::Descale(Descale::Store)) || !session.settings.is_descaling
}

/// Whether the program must not be delayed by a write to the EEPROM.
pub(super) fn defers_storage(session: &Session) -> bool {
    let State::Running(running) = session.state else { return false };
    let is_question = running.codes().step == Codes::ENDED_DESCALING;
    !match running.step() {
        Step::Descale(step) => is_question || matches!(step, Descale::Resume | Descale::Start | Descale::Store),
        Step::Empty(step) => matches!(step, Empty::Mark | Empty::Store),
        Step::Fill(step) => matches!(step, Fill::Ask | Fill::Store),
        Step::Cleaning(_)
        | Step::Coffee(_)
        | Step::End(_)
        | Step::Exercise(_)
        | Step::Filter(_)
        | Step::Flush(_)
        | Step::Milk(_)
        | Step::Refill(_)
        | Step::Repair(_)
        | Step::Water(_) => false,
    }
}
