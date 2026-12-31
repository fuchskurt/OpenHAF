//! Full-duplex exchange of a request and a reply with the control board.

#[cfg(test)] mod tests;

use crate::frame::{Frame, LONGEST};

/// Header of all frames of this link.
pub(crate) const HEADER: u8 = 0xF0;
/// Minimum of the length byte.
const LEAST: u8 = 5;
/// Bytes that tell the length of a frame.
const HEAD: usize = 2;

/// Result of a received byte.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[expect(clippy::exhaustive_enums, reason = "the interrupt handles each of them")]
pub enum Outcome {
    /// The second byte follows.
    Continue,
    /// The byte does not belong to a frame. The peripheral has to be reset
    /// for the next exchange.
    Reject,
    /// This many bytes follow, at least 4. They go to [`Exchange::finish`].
    Rest(usize),
}

/// Exchange of two frames, which start at the same time. It ends after as many
/// bytes as the longer one has.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Exchange {
    /// Length of the reply.
    reply:   usize,
    /// Received frame so far.
    request: Frame,
}

impl Exchange {
    /// Get the request with the bytes after the first two. Its check value is
    /// not checked.
    #[inline]
    #[must_use = "the request has to be handled"]
    pub fn finish<I>(mut self, rest: I) -> Frame
    where
        I: IntoIterator<Item = u8>,
    {
        let missing = self.length().saturating_sub(HEAD);
        for byte in rest.into_iter().take(missing) {
            self.request.append(byte);
        }
        self.request
    }

    /// Get the number of bytes of the request, once its second byte is there.
    fn length(&self) -> usize { self.request.bytes().get(1).map_or(0, |&last| usize::from(last).saturating_add(1)) }

    /// Create an exchange that sends `reply`.
    #[inline]
    #[must_use = "the exchange waits for bytes"]
    pub fn new(reply: &Frame) -> Self { Self { reply: reply.bytes().len(), request: Frame::empty() } }

    /// Handle one of the first two bytes.
    #[inline]
    #[must_use = "the exchange may be over"]
    #[optimize(speed)]
    pub fn receive(&mut self, byte: u8) -> Outcome {
        let is_first = self.request.bytes().is_empty();
        let is_valid = if is_first { byte == HEADER } else { byte >= LEAST && usize::from(byte) < LONGEST };
        if !is_valid || self.request.bytes().len() >= HEAD {
            return Outcome::Reject;
        }
        self.request.append(byte);
        if is_first { Outcome::Continue } else { Outcome::Rest(self.length().max(self.reply).saturating_sub(HEAD)) }
    }
}
