//! Answers to the requests that this board handles itself.

#[cfg(test)] mod tests;

use crate::{
    frame::Draft,
    request::{Header, Request},
};
use ecam_model::command::Action;
use ecam_settings::{
    id::Id,
    parameters::{Parameters, REMOTE},
};

/// Subcode of the answers of this board.
const LOCAL: u8 = 0x0F;
/// Maximum number of values, which a frame of the control board can contain.
const VALUES: u8 = 34;
/// Function code of the service.
pub const SERVICE: u8 = 0x65;

/// What a request may do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Grants {
    /// Let the radio module control the machine.
    Control,
    /// Nothing special.
    Nothing,
}

/// Answer with its effects.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Answer {
    /// Frame without its check value.
    pub draft:   Draft,
    /// Parameter that was changed.
    pub written: Option<Id>,
}

/// Get the action with the `number` of a telegram.
pub const fn action(number: u8) -> Action {
    match number {
        1 => Action::Start,
        2 => Action::Learn,
        3 => Action::More,
        4 => Action::Confirm,
        5 => Action::Stop,
        7 => Action::Check,
        8 => Action::StartChecked,
        _ => Action::None,
    }
}

/// Get the answer to `request` with `opcode`.
pub fn answer((header, opcode): (Header, u8), request: Request, parameters: &mut Parameters) -> Answer {
    let mut written = None;
    let mut draft = Draft::new(header.answer());
    match request {
        Request::Read { count, first } => {
            draft.extend(&[opcode, LOCAL]);
            draft.extend(&first.to_be_bytes());
            for offset in 0..u16::from(count.min(VALUES)) {
                let value = first.checked_add(offset).map_or(0, |external| parameters.read(external));
                draft.extend(&value.to_be_bytes());
            }
        },
        Request::Write { external, value } => {
            let grants = if header == Header::Crc { Grants::Nothing } else { Grants::Control };
            let (id, is_refused) = write(grants, external, value, parameters);
            written = id;
            draft.extend(&[opcode, LOCAL]);
            draft.extend(&external.to_be_bytes());
            draft.extend(&[is_refused.into()]);
        },
    }
    Answer { draft, written }
}

/// Set a parameter, and get its identifier and whether a part of the value was
/// refused.
pub fn write(grants: Grants, external: u16, value: u32, parameters: &mut Parameters) -> (Option<Id>, bool) {
    let is_permission =
        Id::from_external(external) == Some(Id::RADIO) && value & REMOTE != 0 && !parameters.settings().is_remote;
    let is_masked = is_permission && grants == Grants::Nothing;
    let allowed = if is_masked { value & !REMOTE } else { value };
    let written = parameters.write(external, allowed).ok();
    (written, written.is_none() || is_masked)
}
