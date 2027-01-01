//! Messages of an update between the radio module and the display board.

use crate::{
    exchange::{CONTENT, Program},
    seal::{Label, WORD, WORD_U32},
};

/// Kind of a message from the radio module to the display board.
pub const REQUEST: u8 = 0x07;

/// Kind of the answer to a [`REQUEST`].
pub const ANSWER: u8 = 0x87;

/// Longest data of a [`Request::Write`].
pub const DATA: usize = 160;

/// Bytes of an answer.
pub const LENGTH: usize = 12;

/// First byte of a message of an update.
const MAGIC: u8 = 0xF5;

/// Version of the messages. The loader in a machine keeps it for good.
const VERSION: u8 = 1;

/// State of the room with a whole firmware, 0 for one without.
const WHOLE: u8 = 2;

/// Bit of an answer in its command.
const IS_ANSWER: u8 = 0x80;

/// Bytes that a restart needs behind its command.
const RESTART: [u8; 2] = [0xB0, 0x07];

/// Command of a begin.
const BEGIN: u8 = 3;

/// Command of a finish.
const FINISH: u8 = 5;

/// Bytes of a label: length, check value and version.
const LABEL: usize = 11;

/// Part of a firmware.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Part<'content> {
    /// Content, 16 to 160 bytes and a multiple of 16.
    pub data:   &'content [u8],
    /// Distance from the start of the firmware, a multiple of 16.
    pub offset: u32,
}

/// What the radio module asks for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Request<'content> {
    /// Erase the room.
    Begin(Label),
    /// Check the firmware and seal it.
    Finish(Label),
    /// Stay in the loader.
    Hold,
    /// Restart into the loader.
    Restart,
    /// Leave the loader.
    Start,
    /// Write a part of the firmware.
    Write(Part<'content>),
}

impl<'content> Request<'content> {
    /// Read the content of a message: the command, and its request if it is a
    /// valid one. `None` for a message of another use.
    #[inline]
    #[must_use = "the request has to be answered"]
    pub fn read(content: &'content [u8]) -> Option<(u8, Option<Self>)> {
        let (&[MAGIC, command], body) = content.split_first_chunk::<2>()? else { return None };
        let request = match (command, body) {
            (1, &[]) => Some(Self::Hold),
            (2, _) if *body == RESTART => Some(Self::Restart),
            (BEGIN, _) => label(body).map(Self::Begin),
            (4, _) => body
                .split_first_chunk::<4>()
                .map(|(offset, data)| (u32::from_le_bytes(*offset), data))
                .filter(|&(offset, data)| {
                    offset.is_multiple_of(WORD_U32)
                        && data.len().is_multiple_of(WORD)
                        && !data.is_empty()
                        && data.len() <= DATA
                })
                .map(|(offset, data)| Self::Write(Part { data, offset })),
            (FINISH, _) => label(body).map(Self::Finish),
            (6, &[]) => Some(Self::Start),
            _ => None,
        };
        Some((command, request))
    }

    /// Put the request into `buffer`, and get its bytes.
    #[inline]
    pub fn write<'buffer>(&self, buffer: &'buffer mut [u8; CONTENT]) -> &'buffer [u8] {
        let mut labels = [0; LABEL];
        let place = if let Self::Write(part) = *self { part.offset } else { 0 }.to_le_bytes();
        let (command, parts): (u8, [&[u8]; 2]) = match *self {
            Self::Begin(label) => (BEGIN, [fill(&mut labels, label), &[]]),
            Self::Finish(label) => (FINISH, [fill(&mut labels, label), &[]]),
            Self::Hold => (1, [&[], &[]]),
            Self::Restart => (2, [&RESTART, &[]]),
            Self::Start => (6, [&[], &[]]),
            Self::Write(part) => (4, [&place, part.data]),
        };
        let mut length = 0_usize;
        for (into, &from) in buffer.iter_mut().zip([MAGIC, command].iter().chain(parts.into_iter().flatten())) {
            *into = from;
            length = length.saturating_add(1);
        }
        buffer.get(..length).unwrap_or_default()
    }
}

/// Outcome of a request.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    /// It runs, and is to be asked again.
    Busy,
    /// It is done.
    Done,
    /// The flash failed.
    Failed,
    /// It is not valid, or not possible now.
    Refused,
}

impl Outcome {
    /// Get its number.
    const fn number(self) -> u8 {
        match self {
            Self::Done => 0,
            Self::Busy => 1,
            Self::Refused => 2,
            Self::Failed => 3,
        }
    }
}

/// Answer to a request.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Answer {
    /// Command of the request.
    pub command:  u8,
    /// Outcome.
    pub outcome:  Outcome,
    /// Program that answers.
    pub program:  Program,
    /// Progress of an erase in 1/1000, else 0.
    pub progress: u16,
    /// Version of the whole firmware, `None` without one.
    pub version:  Option<[u8; 3]>,
}

impl Answer {
    /// Read an answer, `None` for a message of another use or version.
    #[inline]
    #[must_use = "the answer is only read"]
    pub fn read(content: &[u8]) -> Option<Self> {
        let (bytes, _later) = content.split_first_chunk::<LENGTH>()?;
        let &[MAGIC, command, outcome, VERSION, program, major, minor, patch, state, _reserved, low, high] = bytes
        else {
            return None;
        };
        Some(Self {
            command:  command.checked_sub(IS_ANSWER)?,
            outcome:  [Outcome::Busy, Outcome::Done, Outcome::Failed, Outcome::Refused]
                .into_iter()
                .find(|own| own.number() == outcome)?,
            program:  match program {
                0 => Program::Loader,
                1 => Program::Firmware,
                _ => return None,
            },
            progress: u16::from_le_bytes([low, high]),
            version:  match state {
                0 => None,
                WHOLE => Some([major, minor, patch]),
                _ => return None,
            },
        })
    }

    /// Get its bytes.
    #[inline]
    #[must_use = "the bytes are only made"]
    pub const fn to_bytes(&self) -> [u8; LENGTH] {
        let program = match self.program {
            Program::Loader => 0,
            Program::Firmware => 1,
        };
        let ([major, minor, patch], state) = match self.version {
            None => ([0; 3], 0),
            Some(version) => (version, WHOLE),
        };
        let [low, high] = self.progress.to_le_bytes();
        let outcome = self.outcome.number();
        // The byte behind the state is reserved.
        [MAGIC, self.command | IS_ANSWER, outcome, VERSION, program, major, minor, patch, state, 0, low, high]
    }
}

/// Put a label into its bytes.
fn fill(bytes: &mut [u8; LABEL], label: Label) -> &[u8] {
    let (length, sum) = (label.length().to_le_bytes(), label.checksum().to_le_bytes());
    for (into, from) in bytes.iter_mut().zip(length.into_iter().chain(sum).chain(label.version())) {
        *into = from;
    }
    bytes
}

/// Read the label behind a command.
fn label(bytes: &[u8]) -> Option<Label> {
    let (length, rest) = bytes.split_first_chunk()?;
    let (sum, version) = rest.split_first_chunk()?;
    Label::new(u32::from_le_bytes(*length), u32::from_le_bytes(*sum), *version.as_array()?)
}

#[cfg(test)]
mod tests {
    use super::{Answer, DATA, Outcome, Part, Request};
    use crate::{
        exchange::{CONTENT, Program},
        seal::Label,
    };

    #[test]
    fn requests_have_the_bytes_of_the_documentation() {
        let label = Label::new(0x1_2340, 0x8899_AABB, [1, 2, 3]);
        let data = [7; 16];
        let mut buffer = [0; CONTENT];
        for (request, bytes) in [
            (Request::Hold, &[0xF5, 1][..]),
            (Request::Restart, &[0xF5, 2, 0xB0, 7]),
            (label.map_or(Request::Hold, Request::Begin), &[
                0xF5, 3, 0x40, 0x23, 1, 0, 0xBB, 0xAA, 0x99, 0x88, 1, 2, 3,
            ]),
            (Request::Write(Part { data: &data, offset: 0x210 }), &[
                0xF5, 4, 0x10, 2, 0, 0, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7,
            ]),
            (label.map_or(Request::Hold, Request::Finish), &[
                0xF5, 5, 0x40, 0x23, 1, 0, 0xBB, 0xAA, 0x99, 0x88, 1, 2, 3,
            ]),
            (Request::Start, &[0xF5, 6]),
        ] {
            assert_eq!(request.write(&mut buffer), bytes, "{request:?}");
            assert_eq!(Request::read(bytes).and_then(|(_, read)| read), Some(request), "{bytes:?}");
        }
    }

    #[test]
    fn requests_that_are_not_valid_are_named() {
        for bytes in [
            &[0xF5, 0][..],
            &[0xF5, 7],
            &[0xF5, 1, 0],
            &[0xF5, 2],
            &[0xF5, 2, 0xB0, 8],
            &[0xF5, 3, 0, 4, 0, 0, 0, 0, 0, 0, 1, 2],
            &[0xF5, 3, 0, 3, 0, 0, 0, 0, 0, 0, 1, 2, 3],
            &[0xF5, 3, 0, 0x80, 1, 0, 0, 0, 0, 0, 1, 2, 3],
            &[0xF5, 3, 4, 4, 0, 0, 0, 0, 0, 0, 1, 2, 3],
            &[0xF5, 4, 0, 0, 0, 0],
            &[0xF5, 4, 0, 0, 0, 0, 1, 2, 3, 4],
            &[0xF5, 4, 4, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16],
            &[0xF5, 6, 1],
        ] {
            let command = bytes.get(1).copied().unwrap_or_default();
            assert_eq!(Request::read(bytes), Some((command, None)), "{bytes:?}");
        }
        let mut long = [0xFF; CONTENT];
        long.first_chunk_mut().into_iter().for_each(|head| *head = [0xF5, 4, 0, 0, 0, 0]);
        assert!(
            Request::read(long.get(..DATA.strict_add(6)).unwrap_or_default()).is_some_and(|(_, own)| own.is_some()),
            "all"
        );
        assert_eq!(Request::read(long.get(..DATA.strict_add(10)).unwrap_or_default()), Some((4, None)), "too long");
        for bytes in [&[][..], &[0xF5], &[0xF4, 1]] {
            assert_eq!(Request::read(bytes), None, "another use of {bytes:?}");
        }
    }

    #[test]
    fn an_answer_has_the_bytes_of_the_documentation() {
        let answer = Answer {
            command:  3,
            outcome:  Outcome::Busy,
            program:  Program::Loader,
            progress: 0x0102,
            version:  Some([7, 8, 9]),
        };
        let bytes = [0xF5, 0x83, 1, 1, 0, 7, 8, 9, 2, 0, 2, 1];
        assert_eq!(answer.to_bytes(), bytes, "of the loader");
        assert_eq!(Answer::read(&bytes), Some(answer), "and back");
        let empty = Answer { version: None, ..answer };
        assert_eq!(empty.to_bytes(), [0xF5, 0x83, 1, 1, 0, 0, 0, 0, 0, 0, 2, 1], "without a firmware");
        assert_eq!(Answer::read(&empty.to_bytes()), Some(empty), "and back");
        let firmware = Answer { program: Program::Firmware, outcome: Outcome::Refused, ..answer };
        assert_eq!(Answer::read(&firmware.to_bytes()), Some(firmware), "of the firmware");
        for place in [0, 1, 2, 3, 4, 8] {
            let mut other = bytes;
            other.iter_mut().skip(place).take(1).for_each(|byte| *byte = 0x44);
            assert_eq!(Answer::read(&other), None, "byte {place}");
        }
    }
}
