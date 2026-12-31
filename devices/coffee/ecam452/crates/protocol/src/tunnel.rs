//! Request of the radio module for the control board.

use crate::{
    check::Check,
    frame::{Draft, Frame},
    request::Header,
};
use ecam_model::{checksum::Checksum, time::Millis};

/// Subcode of the operations that the control board answers.
pub const REMOTE: u8 = 0xF0;
/// Operations that tell the control board something and get no answer from it.
const NEWS: [u8; 4] = [0xE8, 0xE9, 0xED, 0xEF];
/// Maximum number of bytes that fit a frame of the control board.
const LIMIT: usize = 145;
/// Time in milliseconds for the answer of the control board.
pub const TIMEOUT: u32 = 500;

/// Request that waits for its answer.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Tunnel {
    /// When the request is given up.
    end:     Millis,
    /// Whether the control board has the request.
    is_sent: bool,
    /// Operation.
    opcode:  u8,
    /// Request.
    request: Frame,
    /// Number of the request of the radio module.
    tag:     u8,
}

impl Tunnel {
    /// Whether the operation has an answer.
    pub fn has_answer(&self) -> bool { !NEWS.contains(&self.opcode) }

    /// Whether the control board has the request, so that an answer can come.
    pub const fn is_asked(&self) -> bool { self.is_sent }

    /// Whether the time for the answer is over.
    pub fn is_late(&self, now: Millis) -> bool { now >= self.end }

    /// Whether the control board has the request and no answer comes.
    pub fn is_over(&self) -> bool { self.is_sent && !self.has_answer() }

    /// Create the wait for the answer to an operation `opcode` with `data`,
    /// `None` if it is unknown or too long for the control board.
    pub fn new(now: Millis, tag: u8, (opcode, data): (u8, &[u8]), checksum: &mut dyn Checksum) -> Option<Self> {
        let is_known = matches!(
            opcode,
            0x83 | 0x90 | 0x95 | 0xA1 | 0xA3..=0xA6 | 0xA8..=0xAD | 0xB0 | 0xB9..=0xBD | 0xE3
        ) || NEWS.contains(&opcode);
        let mut draft = Draft::new(Header::CRC);
        draft.extend(&[opcode, REMOTE]);
        draft.extend(data);
        let request = draft.seal(Check::Crc, checksum);
        let is_valid = is_known && request.bytes().len() <= LIMIT;
        is_valid.then_some(Self { end: now.after(TIMEOUT), is_sent: false, opcode, request, tag })
    }

    /// Get the operation of the request.
    pub const fn opcode(&self) -> u8 { self.opcode }

    /// Get the number of the request of the radio module.
    pub const fn tag(&self) -> u8 { self.tag }

    /// Get the request for the control board once.
    pub const fn take(&mut self) -> Option<&Frame> {
        if self.is_sent {
            return None;
        }
        self.is_sent = true;
        Some(&self.request)
    }
}
