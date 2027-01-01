//! Exchange between the display board and the power board: both send a block of
//! the same length at the same time.

use crate::time::{Moment, Span};
use ecam_model::checksum::Checksum;

/// Length of a block.
pub const LENGTH: usize = 192;

/// Longest content of a message.
pub const CONTENT: usize = 180;

/// First byte of a block.
const MAGIC: u8 = 0xE5;

/// Version of the blocks. The loader in a machine keeps it for good.
const VERSION: u8 = 1;

/// Bytes before the content: magic, version, flags, kind, tag and length.
const HEAD: usize = 6;

/// Place of the check value.
const SUM: usize = LENGTH.strict_sub(4);

/// Flag of a user who touches the display.
const ACTIVE: u8 = 1;

/// Flag of the loader.
const LOADER: u8 = 2;

/// Shortest pause after an exchange.
const PAUSE: Span = Span::millis(2);

/// Pause after a damaged block, in which the power board starts anew.
const LONG_PAUSE: Span = Span::millis(30);

/// Time without a valid block after which the other side counts as absent.
pub const ABSENT: Span = Span::millis(500);

const _: () = assert!(HEAD.strict_add(CONTENT) <= SUM, "a block has room for the longest content");

/// Bytes of a block.
pub type Block = [u8; LENGTH];

/// Which program of the display board sends.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Program {
    /// Firmware.
    #[default]
    Firmware,
    /// Loader.
    Loader,
}

/// Time from one exchange to the next one.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tempo {
    /// 10 ms.
    #[default]
    Calm,
    /// 4 ms, for an update.
    Quick,
}

impl Tempo {
    /// Get the time.
    const fn period(self) -> Span {
        match self {
            Self::Calm => Span::millis(10),
            Self::Quick => Span::millis(4),
        }
    }
}

/// Whether somebody uses the display.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum User {
    /// Somebody touches it.
    Active,
    /// Nobody does.
    #[default]
    Away,
}

/// Times of the exchanges, which the display board begins.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Pace {
    /// Next exchange.
    next: Moment,
}

impl Pace {
    /// Whether the next exchange begins.
    #[inline]
    #[must_use = "the exchange has to begin"]
    pub const fn is_due(&self, now: Moment) -> bool { self.next.is_reached(now) }

    /// Plan the exchange after one whose block was damaged.
    #[inline]
    pub const fn miss(&mut self, end: Moment) { self.next = end.after(LONG_PAUSE); }

    /// Plan the first exchange after a start. A reset can have broken one off.
    #[inline]
    #[must_use = "the exchanges follow it"]
    pub const fn new(now: Moment) -> Self { Self { next: now.after(LONG_PAUSE) } }

    /// Plan the exchange after one with a valid block.
    #[inline]
    pub const fn plan(&mut self, begin: Moment, end: Moment, tempo: Tempo) {
        let (regular, earliest) = (begin.after(tempo.period()), end.after(PAUSE));
        self.next = if regular.is_reached(earliest) { earliest } else { regular };
    }
}

/// What each block tells beside its message.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Sender {
    /// Program.
    pub program: Program,
    /// User.
    pub user:    User,
}

/// Message with its content.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Message {
    /// Content, 0 behind its end.
    bytes:  [u8; CONTENT],
    /// Kind, 0 for none.
    kind:   u8,
    /// Length of the content.
    length: usize,
    /// Number of a request, which its answer repeats.
    tag:    u8,
}

impl Message {
    /// Block without a message.
    pub const NONE: Self = Self { bytes: [0; CONTENT], kind: 0, length: 0, tag: 0 };

    /// Get the content.
    #[inline]
    #[must_use = "the content is only read"]
    pub fn content(&self) -> &[u8] { self.bytes.get(..self.length).unwrap_or_default() }

    /// Get the kind, 0 for none.
    #[inline]
    #[must_use = "the kind is only read"]
    pub const fn kind(&self) -> u8 { self.kind }

    /// Create a message, `None` if the content is too long.
    #[inline]
    #[must_use = "the message is only made"]
    pub fn new(kind: u8, tag: u8, content: &[u8]) -> Option<Self> {
        let mut bytes = [0; CONTENT];
        bytes.get_mut(..content.len())?.copy_from_slice(content);
        Some(Self { bytes, kind, length: content.len(), tag })
    }

    /// Read a block, `None` for a damaged one or another version.
    #[inline]
    #[must_use = "the message has to be handled"]
    pub fn read(block: &Block, checksum: &mut dyn Checksum) -> Option<(Sender, Self)> {
        let (told, sum) = block.split_last_chunk::<4>()?;
        let (&[MAGIC, VERSION, flags, kind, tag, length], rest) = told.split_first_chunk::<HEAD>()? else {
            return None;
        };
        if checksum.crc32(told) != u32::from_le_bytes(*sum) {
            return None;
        }
        let sender = Sender {
            program: if flags & LOADER == 0 { Program::Firmware } else { Program::Loader },
            user:    if flags & ACTIVE == 0 { User::Away } else { User::Active },
        };
        let message = Self::new(kind, tag, rest.get(..usize::from(length))?)?;
        Some((sender, message))
    }

    /// Get the tag.
    #[inline]
    #[must_use = "the tag is only read"]
    pub const fn tag(&self) -> u8 { self.tag }

    /// Get the block for this message.
    #[inline]
    #[must_use = "the block is only made"]
    pub fn to_block(&self, sender: Sender, checksum: &mut dyn Checksum) -> Block {
        let program = match sender.program {
            Program::Firmware => 0,
            Program::Loader => LOADER,
        };
        let user = match sender.user {
            User::Active => ACTIVE,
            User::Away => 0,
        };
        let head = [MAGIC, VERSION, program | user, self.kind, self.tag, self.length.saturating_cast()];
        let mut block = [0; LENGTH];
        for (into, from) in block.iter_mut().zip(head.iter().chain(self.content())) {
            *into = *from;
        }
        if let Some((told, sum)) = block.split_last_chunk_mut::<4>() {
            *sum = checksum.crc32(told).to_le_bytes();
        }
        block
    }
}

#[cfg(test)]
mod tests {
    use super::{CONTENT, LENGTH, Message, Pace, Program, Sender, Tempo, User};
    use crate::time::{Moment, Span};
    use ecam_model::checksum::Software;

    #[test]
    fn a_block_keeps_its_message() {
        for (program, user) in [(Program::Firmware, User::Away), (Program::Loader, User::Active)] {
            let sender = Sender { program, user };
            for length in [0, 1, CONTENT] {
                let message = Message::new(7, 9, [0xA5; CONTENT].get(..length).unwrap_or_default());
                let block = message.map(|sent| sent.to_block(sender, &mut Software));
                let read = block.and_then(|bytes| Message::read(&bytes, &mut Software));
                assert_eq!(read, message.map(|sent| (sender, sent)), "{length} bytes");
                assert_eq!(read.map(|(_, got)| got.content().len()), Some(length), "all of them");
            }
        }
        assert_eq!(Message::new(1, 1, &[0; CONTENT.strict_add(1)]), None, "too long");
    }

    #[test]
    fn a_damaged_block_has_no_message() {
        let block = Message::NONE.to_block(Sender::default(), &mut Software);
        for place in 0..LENGTH {
            let mut damaged = block;
            damaged.iter_mut().skip(place).take(1).for_each(|byte| *byte ^= 0x10);
            assert_eq!(Message::read(&damaged, &mut Software), None, "byte {place}");
        }
        for level in [0, 0xFF] {
            assert_eq!(Message::read(&[level; LENGTH], &mut Software), None, "a line that stays at {level:#X}");
        }
    }

    #[test]
    fn exchanges_keep_their_pace() {
        let start = Moment::new(u32::MAX);
        let mut pace = Pace::new(start);
        assert!(!pace.is_due(start.after(Span::millis(29))), "the power board gets in step");
        assert!(pace.is_due(start.after(Span::millis(30))), "the first one");
        for (tempo, length, next) in
            [(Tempo::Calm, 800, 10_000_u32), (Tempo::Quick, 800, 4_000), (Tempo::Quick, 3_000, 5_000)]
        {
            pace.plan(start, start.after(Span::micros(length)), tempo);
            assert!(!pace.is_due(start.after(Span::micros(next.strict_sub(1)))), "{tempo:?} after {length} µs");
            assert!(pace.is_due(start.after(Span::micros(next))), "{tempo:?} after {length} µs");
        }
        pace.miss(start);
        assert!(!pace.is_due(start.after(Span::millis(29))), "the power board starts anew");
        assert!(pace.is_due(start.after(Span::millis(30))), "and is ready");
    }

    #[test]
    fn the_bytes_of_a_block_are_fixed() {
        let sender = Sender { program: Program::Loader, user: User::Away };
        let block =
            Message::new(0x87, 3, &[1, 2]).map_or([0; LENGTH], |message| message.to_block(sender, &mut Software));
        assert_eq!(block.first_chunk(), Some(&[0xE5, 1, 2, 0x87, 3, 2, 1, 2, 0]), "head and content");
        assert_eq!(block.last_chunk::<4>().map(|sum| u32::from_le_bytes(*sum)), Some(0x2FA7_EB61), "check value");
    }
}
