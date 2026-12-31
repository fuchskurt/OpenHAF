//! Frames: a body with a checksum, without zeros between two zeros.

use deskshift_model::checksum::{Checksum, crc32};

/// Longest content of a message.
pub const LONGEST: usize = 48;

/// Kind and tag before the content.
const HEAD: usize = 2;

/// Length of the checksum.
const CHECKSUM: usize = 4;

/// Longest body: head, content and checksum.
const BODY: usize = LONGEST.strict_add(HEAD).strict_add(CHECKSUM);

/// Longest frame: the body, its code byte and the zeros at both ends.
pub const FRAME: usize = BODY.strict_add(3);

/// Byte between two frames.
const END: u8 = 0;

/// Bytes with a length, at most `ROOM`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Bytes<const ROOM: usize> {
    /// Memory.
    bytes:  [u8; ROOM],
    /// Number of used bytes.
    length: usize,
}

impl<const ROOM: usize> Bytes<ROOM> {
    /// Add `bytes`, `None` if they find no room.
    #[inline]
    #[must_use = "the bytes may find no room"]
    pub fn append(&mut self, bytes: &[u8]) -> Option<()> {
        let end = self.length.checked_add(bytes.len())?;
        self.bytes.get_mut(self.length..end)?.copy_from_slice(bytes);
        self.length = end;
        Some(())
    }

    /// Get the used bytes.
    #[inline]
    #[must_use = "the bytes are only read"]
    pub fn as_slice(&self) -> &[u8] { self.bytes.get(..self.length).unwrap_or_default() }

    /// Create without bytes.
    #[inline]
    #[must_use = "the memory is only made"]
    pub const fn new() -> Self { Self { bytes: [0; ROOM], length: 0 } }
}

impl<const ROOM: usize> Default for Bytes<ROOM> {
    #[inline]
    fn default() -> Self { Self::new() }
}

/// Message without its meaning.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Packet {
    /// Content.
    pub content: Bytes<LONGEST>,
    /// Kind of the message.
    pub kind:    u8,
    /// Number of the request, which its answer repeats.
    pub tag:     u8,
}

impl Packet {
    /// Read a packet from the body of a frame, `None` if it is damaged.
    fn from_body<C>(body: &[u8], checksum: &mut C) -> Option<Self>
    where
        C: Checksum,
    {
        let (told, sum) = body.split_last_chunk::<CHECKSUM>()?;
        if crc32(checksum, told).to_le_bytes() != *sum {
            return None;
        }
        let (&[kind, tag], rest) = told.split_first_chunk::<HEAD>()?;
        let mut content = Bytes::new();
        content.append(rest)?;
        Some(Self { content, kind, tag })
    }

    /// Get the frame, `None` for a content that is too long.
    #[inline]
    #[must_use = "the frame is only made"]
    pub fn to_frame<C>(&self, checksum: &mut C) -> Option<Bytes<FRAME>>
    where
        C: Checksum,
    {
        let mut body = Bytes::<BODY>::new();
        body.append(&[self.kind, self.tag])?;
        body.append(self.content.as_slice())?;
        let sum = crc32(checksum, body.as_slice()).to_le_bytes();
        body.append(&sum)?;
        let mut frame = Bytes::new();
        // The first zero ends what noise has begun.
        frame.append(&[END])?;
        for run in body.as_slice().split(|&byte| byte == END) {
            // The body is shorter than the longest run without a zero.
            frame.append(&[run.len().saturating_add(1).saturating_cast()])?;
            frame.append(run)?;
        }
        frame.append(&[END])?;
        Some(frame)
    }
}

/// Collects the bytes of a serial port into packets.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Parser {
    /// Body so far.
    body:  Bytes<BODY>,
    /// Bytes until the next code byte.
    left:  u8,
    /// Progress.
    state: State,
}

/// What a byte completes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Received {
    /// A damaged frame.
    Damaged,
    /// Nothing yet.
    Nothing,
    /// A packet.
    Packet(Packet),
}

/// Progress of a frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum State {
    /// Within a frame.
    Body,
    /// Behind a zero.
    Ready,
    /// In a frame that is damaged.
    Skipping,
    /// Before the first zero.
    #[default]
    Waiting,
}

impl Parser {
    /// Handle a `byte`, and get the packet that it completes.
    #[inline]
    #[must_use = "the packet has to be handled"]
    pub fn receive<C>(&mut self, byte: u8, checksum: &mut C) -> Received
    where
        C: Checksum,
    {
        if byte == END {
            let is_whole = self.state == State::Body && self.left == 0;
            let packet = if is_whole { Packet::from_body(self.body.as_slice(), checksum) } else { None };
            // Two zeros follow each other between frames.
            let was_empty = matches!(self.state, State::Ready | State::Waiting);
            *self = Self { body: Bytes::new(), left: 0, state: State::Ready };
            return match packet {
                Some(whole) => Received::Packet(whole),
                None if was_empty => Received::Nothing,
                None => Received::Damaged,
            };
        }
        let is_stored = match self.state {
            State::Skipping | State::Waiting => return Received::Nothing,
            State::Ready => {
                self.state = State::Body;
                self.left = byte.wrapping_sub(1);
                true
            },
            State::Body if self.left == 0 => {
                self.left = byte.wrapping_sub(1);
                self.body.append(&[END]).is_some()
            },
            State::Body => {
                self.left = self.left.wrapping_sub(1);
                self.body.append(&[byte]).is_some()
            },
        };
        if !is_stored {
            self.state = State::Skipping;
        }
        Received::Nothing
    }

    /// Wait for the next frame, for example after a line error.
    #[inline]
    pub fn reset(&mut self) { *self = Self::default(); }
}

#[cfg(test)] mod tests;
