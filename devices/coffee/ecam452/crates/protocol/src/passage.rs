//! Request of the radio module that the display board answers.

use crate::packet::Packet;
use ecam_display::exchange::Message;
use ecam_messages::request::{ANSWER, Outcome, PASS};
use ecam_model::time::Millis;

/// Time in milliseconds for the answer of the display board.
const LIMIT: u32 = 1_000;

/// Request that waits for its answer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Passage {
    /// When the request is given up.
    end:     Millis,
    /// Request with a tag of this board.
    request: Packet,
    /// Tag of the radio module.
    tag:     u8,
}

impl Passage {
    /// Get the message for the radio module if `message` is the answer. One
    /// that leaves no room for the outcome is none.
    pub fn answer(&self, message: &Message) -> Option<Packet> {
        let mut packet = outcome(self.tag, Outcome::Done);
        let is_answer = message.kind() == PASS | ANSWER && message.tag() == self.request.tag();
        (is_answer && packet.extend(message.content()).is_some()).then_some(packet)
    }

    /// Get the message for the radio module when the time is over.
    pub fn give_up(&self) -> Packet { outcome(self.tag, Outcome::Silent) }

    /// Whether the time for the answer is over.
    pub fn is_late(&self, now: Millis) -> bool { now >= self.end }

    /// Create the wait for the answer to `packet`, which gets the tag `own`.
    pub const fn new(now: Millis, own: u8, packet: &Packet) -> Self {
        Self { end: now.after(LIMIT), request: packet.tagged(own), tag: packet.tag() }
    }

    /// Get the request for the display board.
    pub const fn request(&self) -> Packet { self.request }
}

/// Get the answer with the `outcome` of a request with this `tag`.
pub fn outcome(tag: u8, outcome: Outcome) -> Packet {
    let mut packet = Packet::new(PASS | ANSWER, tag);
    packet.add(&[outcome.code()]);
    packet
}
