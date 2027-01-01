//! Answers of the firmware of the display board.

use crate::{
    request::{MARK, SUMS},
    tile::Place,
};
use core::{iter, num::NonZeroU8};
use ecam_display::{
    exchange::{CONTENT, Message},
    trial::Program,
    update::ANSWER,
};

/// Version of these messages.
pub const VERSION: u8 = 1;

/// Bit of the command in an answer.
const REPLY: u8 = 0x80;

/// Bit of a Look: the tiles are on the display.
const TILES: u8 = 1;
/// Bit of a Look: the pictures are whole.
const WHOLE: u8 = 2;
/// Bit of a Look: 272 MHz need the plug to be pulled once.
const PLUG: u8 = 4;

/// Bytes of the longest answer: its head and the check values.
const ROOM: usize = SUMS.saturating_cast::<usize>().strict_mul(4).strict_add(4);

// The power board puts its outcome in front.
const _: () = assert!(ROOM < CONTENT, "an answer has room in a block");

/// What became of a request.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Outcome {
    /// Done.
    Done    = 0,
    /// It has to be asked again with the same content.
    Busy    = 1,
    /// Not valid, or not possible now. The sector has to come again.
    Refused = 2,
    /// The external flash is not there or does not keep its bytes.
    Flash   = 3,
}

/// Press of a tile. The radio module does it once for its number.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Press {
    /// Number, which wraps around without 0.
    pub number: NonZeroU8,
    /// Tile.
    pub place:  Place,
}

/// Answer to a Look.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Glance {
    /// Whether the tiles are on the display, so that the radio module looks
    /// more often.
    pub has_tiles:  bool,
    /// Whether 272 MHz need the plug to be pulled once.
    pub needs_plug: bool,
    /// Version of the pictures, `None` without whole ones.
    pub pictures:   Option<[u8; 3]>,
    /// Oldest press that the radio module has not taken.
    pub press:      Option<Press>,
    /// Program that runs.
    pub program:    Program,
}

impl Glance {
    /// Get the bytes behind the head.
    fn to_bytes(self) -> [u8; 7] {
        let flags = (if self.has_tiles { TILES } else { 0 })
            | (if self.pictures.is_some() { WHOLE } else { 0 })
            | (if self.needs_plug { PLUG } else { 0 });
        let [major, minor, patch] = self.pictures.unwrap_or_default();
        let (number, place) = self.press.map_or((0, 0), |own| (own.number.get(), own.place.get()));
        [self.program.number(), flags, major, minor, patch, number, place]
    }
}

/// Get the answer to the `command` of a 07 with this `tag`.
#[inline]
#[must_use = "the answer has to be sent"]
pub fn plain(tag: u8, command: u8, outcome: Outcome) -> Message { message(tag, command, outcome, iter::empty()) }

/// Get the answer to a Look.
#[inline]
#[must_use = "the answer has to be sent"]
pub fn glance(tag: u8, own: Glance) -> Message { message(tag, 1, Outcome::Done, own.to_bytes().into_iter()) }

/// Get the answer to a Sums.
#[inline]
#[must_use = "the answer has to be sent"]
pub fn sums<I>(tag: u8, sums: I) -> Message
where
    I: Iterator<Item = u32>,
{
    message(tag, 4, Outcome::Done, sums.take(SUMS.into()).flat_map(u32::to_le_bytes))
}

/// Create an answer.
#[expect(clippy::as_conversions, reason = "the discriminant is the number of the outcome")]
fn message(tag: u8, command: u8, outcome: Outcome, rest: impl Iterator<Item = u8>) -> Message {
    let mut bytes = [0; ROOM];
    let mut length = 0_usize;
    let head = [MARK, command | REPLY, outcome as u8, VERSION];
    for (into, from) in bytes.iter_mut().zip(head.into_iter().chain(rest)) {
        *into = from;
        length = length.saturating_add(1);
    }
    Message::new(ANSWER, tag, bytes.get(..length).unwrap_or_default()).unwrap_or(Message::NONE)
}

#[cfg(test)]
mod tests {
    use super::{Glance, Outcome, Press, glance, plain, sums};
    use crate::tile::Place;
    use core::num::NonZeroU8;
    use ecam_display::trial::Program;

    #[test]
    fn each_answer_has_its_bytes() {
        let press = NonZeroU8::new(7).zip(Place::new(5)).map(|(number, place)| Press { number, place });
        let own =
            Glance { has_tiles: true, needs_plug: true, pictures: Some([1, 2, 3]), press, program: Program::Steady };
        let message = glance(9, own);
        assert_eq!((message.kind(), message.tag()), (0x87, 9), "kind and tag");
        assert_eq!(message.content(), [0xF6, 0x81, 0, 1, 1, 7, 1, 2, 3, 7, 5], "a Look");
        let empty = Glance {
            has_tiles:  false,
            needs_plug: false,
            pictures:   None,
            press:      None,
            program:    Program::Plain,
        };
        assert_eq!(glance(9, empty).content(), [0xF6, 0x81, 0, 1, 2, 0, 0, 0, 0, 0, 0], "nothing");
        assert_eq!(plain(9, 6, Outcome::Busy).content(), [0xF6, 0x86, 1, 1], "a Store");
        assert_eq!(sums(9, [1, 0x0102_0304].into_iter()).content(), [0xF6, 0x84, 0, 1, 1, 0, 0, 0, 4, 3, 2, 1], "two");
        assert_eq!(sums(9, [0; 60].into_iter()).content().len(), 172, "as many as fit");
    }
}
