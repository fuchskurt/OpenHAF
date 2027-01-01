//! Packets of the radio module: a kind, a tag, a content and a CRC-32, without
//! zeros between two zeros.

#[cfg(test)] mod tests;

use ecam_display::exchange::{CONTENT, Message};
use ecam_model::checksum::Checksum;

/// Baud rate of the port. The loader has another one.
pub const BAUD: u32 = 2_000_000;

/// Longest content, that of the display board, too.
pub const LONGEST: usize = CONTENT;

/// Kind and tag before the content.
const HEAD: usize = 2;

/// Length of the check value.
const TRAILER: usize = 4;

/// Longest body: head, content and check value.
const BODY: usize = LONGEST.strict_add(HEAD).strict_add(TRAILER);

/// Longest packet at the port: the body, its first code byte and the zeros at
/// both ends.
pub const WIRE: usize = BODY.strict_add(3);

/// Byte between two packets.
const END: u8 = 0;

// A code byte tells the place of the next zero.
const _: () = assert!(BODY < 0xFF, "a body without zeros needs one code byte");

/// Bytes with a length, at most `ROOM`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Bytes<const ROOM: usize> {
    /// Memory, 0 behind the end.
    bytes:  [u8; ROOM],
    /// Number of used bytes.
    length: usize,
}

impl<const ROOM: usize> Bytes<ROOM> {
    /// Add `bytes`, `None` if they find no room.
    #[inline(never)]
    pub(crate) fn append(&mut self, bytes: &[u8]) -> Option<()> {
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
    pub(crate) const fn new() -> Self { Self { bytes: [0; ROOM], length: 0 } }
}

/// Packet at the port.
pub type Wire = Bytes<WIRE>;

/// Message without its meaning.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Packet {
    /// Content.
    content: Bytes<LONGEST>,
    /// Kind of the message.
    kind:    u8,
    /// Number of the request, which its answer repeats.
    tag:     u8,
}

impl Packet {
    /// Add `bytes` to the content. Bytes without room are left out as a whole.
    pub(crate) fn add(&mut self, bytes: &[u8]) { _ = self.extend(bytes); }

    /// Get the content.
    pub(crate) fn content(&self) -> &[u8] { self.content.as_slice() }

    /// Add `bytes` to the content, `None` if they find no room.
    pub(crate) fn extend(&mut self, bytes: &[u8]) -> Option<()> { self.content.append(bytes) }

    /// Read a packet from its `body`, `None` if it is damaged.
    fn from_body(body: &[u8], checksum: &mut dyn Checksum) -> Option<Self> {
        let (told, &sum) = body.split_last_chunk::<TRAILER>()?;
        if checksum.crc32(told) != u32::from_le_bytes(sum) {
            return None;
        }
        let (&[kind, tag], rest) = told.split_first_chunk::<HEAD>()?;
        let mut packet = Self::new(kind, tag);
        packet.content.append(rest)?;
        Some(packet)
    }

    /// Get the packet with a `message`.
    #[inline]
    #[must_use = "the packet is only made"]
    pub fn from_message(message: &Message) -> Self {
        let mut packet = Self::new(message.kind(), message.tag());
        // Both have the same room.
        packet.add(message.content());
        packet
    }

    /// Get the kind.
    pub(crate) const fn kind(&self) -> u8 { self.kind }

    /// Create a packet without a content.
    pub(crate) const fn new(kind: u8, tag: u8) -> Self { Self { content: Bytes::new(), kind, tag } }

    /// Get the tag.
    pub(crate) const fn tag(&self) -> u8 { self.tag }

    /// Get the same packet with another `tag`.
    pub(crate) const fn tagged(self, tag: u8) -> Self { Self { tag, ..self } }

    /// Get the message for the display board.
    #[inline(never)]
    #[must_use = "the message is only made"]
    pub fn to_message(&self) -> Message {
        // Both have the same room.
        Message::new(self.kind, self.tag, self.content()).unwrap_or(Message::NONE)
    }

    /// Get the bytes for the port, `None` if they find no room, which never
    /// happens.
    #[inline(never)]
    #[must_use = "the bytes are only made"]
    pub fn to_wire(&self, checksum: &mut dyn Checksum) -> Option<Wire> {
        let mut body = Bytes::<BODY>::new();
        body.append(&[self.kind, self.tag])?;
        body.append(self.content())?;
        let sum = checksum.crc32(body.as_slice()).to_le_bytes();
        body.append(&sum)?;
        let mut wire = Wire::new();
        // The first zero ends what noise has begun.
        wire.append(&[END])?;
        for run in body.as_slice().split(|&byte| byte == END) {
            wire.append(&[run.len().saturating_add(1).saturating_cast()])?;
            wire.append(run)?;
        }
        wire.append(&[END])?;
        Some(wire)
    }
}

/// Bytes of the port that are no packet.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[expect(clippy::exhaustive_structs, reason = "there is nothing more to say")]
pub struct Damaged;

/// Progress of a packet.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum State {
    /// Within it, with the bytes until the next code byte.
    Body(u8),
    /// Behind a zero.
    Ready,
    /// In a damaged one, or before the first zero.
    #[default]
    Skipping,
}

/// Collects the bytes of the port into packets.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Parser {
    /// Body so far.
    body:  Bytes<BODY>,
    /// Progress.
    state: State,
}

impl Parser {
    /// Handle a `byte`, and get the packet that it completes, if there is one.
    ///
    /// # Errors
    ///
    /// Returns an error once for each packet that is damaged or too long.
    #[inline(never)]
    pub fn receive(&mut self, byte: u8, checksum: &mut dyn Checksum) -> Result<Option<Packet>, Damaged> {
        if byte == END {
            let state = self.state;
            let packet = if state == State::Body(0) { Packet::from_body(self.body.as_slice(), checksum) } else { None };
            *self = Self { body: Bytes::new(), state: State::Ready };
            let is_damaged = packet.is_none() && matches!(state, State::Body(_));
            return if is_damaged { Err(Damaged) } else { Ok(packet) };
        }
        let (state, stored) = match self.state {
            State::Skipping => return Ok(None),
            State::Ready => (State::Body(byte.wrapping_sub(1)), Some(())),
            State::Body(0) => (State::Body(byte.wrapping_sub(1)), self.body.append(&[END])),
            State::Body(left) => (State::Body(left.wrapping_sub(1)), self.body.append(&[byte])),
        };
        self.state = if stored.is_some() { state } else { State::Skipping };
        stored.map(|()| None).ok_or(Damaged)
    }

    /// Wait for the next packet, for example after a line error.
    #[inline]
    pub fn reset(&mut self) { *self = Self::default(); }
}

impl Default for Parser {
    #[inline]
    fn default() -> Self { Self { body: Bytes::new(), state: State::Skipping } }
}
