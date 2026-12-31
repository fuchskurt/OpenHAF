//! Frames: a header, the length without the header, content and a check value.

use crate::check::{Check, xor};
use core::fmt::{Debug, Formatter, Result as Written};
use ecam_model::checksum::Checksum;

/// Maximum number of bytes of a frame, which its length byte can tell.
pub const CAPACITY: usize = 256;
/// Maximum number of bytes of a frame of the control board and of a request,
/// the size of the buffers of the original firmware.
pub const LONGEST: usize = 150;

/// Room for the check value.
const TRAILER: usize = 2;

/// Frame with its check value.
#[derive(Clone, PartialEq, Eq)]
pub struct Frame {
    /// Bytes, 0 behind the end.
    bytes:  [u8; CAPACITY],
    /// Number of bytes.
    length: usize,
}

impl Frame {
    /// Add a byte. A full frame stays as it is.
    pub(crate) fn append(&mut self, byte: u8) {
        if let Some(into) = self.bytes.get_mut(self.length) {
            *into = byte;
            self.length = self.length.saturating_add(1);
        }
    }

    /// Get all bytes.
    #[inline]
    #[must_use = "the bytes are only read"]
    pub fn bytes(&self) -> &[u8] { self.bytes.get(..self.length).unwrap_or_default() }

    /// Get the bytes in front of the check value if length and check value are
    /// right.
    pub(crate) fn content(&self, check: Check, checksum: &mut dyn Checksum) -> Option<&[u8]> {
        let bytes = self.bytes();
        let content = match check {
            Check::Crc => {
                let (content, &value) = bytes.split_last_chunk()?;
                (checksum.crc16(content) == u16::from_be_bytes(value)).then_some(content)
            },
            Check::Xor => {
                let (&value, content) = bytes.split_last()?;
                (xor(content) == value).then_some(content)
            },
        }?;
        let last = usize::from(*content.get(1)?);
        (last == self.length.saturating_sub(1)).then_some(content)
    }

    /// Create a frame without bytes.
    pub(crate) const fn empty() -> Self { Self { bytes: [0; CAPACITY], length: 0 } }
}

impl Debug for Frame {
    #[inline]
    fn fmt(&self, f: &mut Formatter<'_>) -> Written { write!(f, "{:02X?}", self.bytes()) }
}

/// Frame in the making. Its length and check value come at the end.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Draft(Frame);

impl Draft {
    /// Add `bytes`. Bytes without room are left out.
    pub(crate) fn extend(&mut self, bytes: &[u8]) {
        for &byte in bytes.iter().take(self.room()) {
            self.0.append(byte);
        }
    }

    /// Create a frame that starts with `header` and its length.
    pub(crate) fn new(header: u8) -> Self {
        let mut frame = Frame::empty();
        frame.append(header);
        frame.append(0);
        Self(frame)
    }

    /// Get the number of bytes that fit in front of the check value.
    pub(crate) const fn room(&self) -> usize { CAPACITY.saturating_sub(TRAILER).saturating_sub(self.0.length) }

    /// Finish the frame with its length and check value.
    pub(crate) fn seal(self, check: Check, checksum: &mut dyn Checksum) -> Frame {
        let Self(mut frame) = self;
        let last = frame.length.saturating_add(match check {
            Check::Crc => 1,
            Check::Xor => 0,
        });
        for length in frame.bytes.iter_mut().skip(1).take(1) {
            *length = last.saturating_cast();
        }
        match check {
            Check::Crc => {
                for byte in checksum.crc16(frame.bytes()).to_be_bytes() {
                    frame.append(byte);
                }
            },
            Check::Xor => {
                let value = xor(frame.bytes());
                frame.append(value);
            },
        }
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::{CAPACITY, Draft, Frame};
    use crate::check::Check;
    use ecam_model::checksum::Software;

    /// Get a finished frame with `content` behind the length.
    fn sealed(header: u8, content: &[u8], check: Check) -> Frame {
        let mut draft = Draft::new(header);
        draft.extend(content);
        draft.seal(check, &mut Software)
    }

    #[test]
    fn frames_get_their_length_and_check_value() {
        assert_eq!(sealed(0xF0, &[0, 1], Check::Crc).bytes(), [0xF0, 5, 0, 1, 0x6A, 0x8C], "a CRC");
        let answer = sealed(0xA0, &[0xA4, 0xF0, 0xCC], Check::Xor);
        assert_eq!(answer.bytes(), [0xA0, 5, 0xA4, 0xF0, 0xCC, 0x68], "an exclusive or");
    }

    #[test]
    fn content_needs_the_right_length_and_check_value() {
        for check in [Check::Crc, Check::Xor] {
            let frame = sealed(0xF0, &[1, 2, 3], check);
            assert_eq!(frame.content(check, &mut Software).map(<[u8]>::len), Some(5), "{check:?}: the content");
            for (index, _) in frame.bytes().iter().enumerate() {
                let mut damaged = Frame::empty();
                for (place, byte) in frame.bytes().iter().enumerate() {
                    damaged.append(if place == index { byte ^ 0x10 } else { *byte });
                }
                assert_eq!(damaged.content(check, &mut Software), None, "{check:?}: byte {index} is wrong");
            }
        }
        assert_eq!(Frame::empty().content(Check::Crc, &mut Software), None, "there is nothing");
    }

    #[test]
    fn a_full_frame_stays_valid() {
        let mut draft = Draft::new(0xF0);
        draft.extend(&[1; 400]);
        assert_eq!(draft.room(), 0, "it is full");
        let frame = draft.seal(Check::Crc, &mut Software);
        assert_eq!(frame.bytes().len(), CAPACITY, "the check value still fits");
        assert!(frame.content(Check::Crc, &mut Software).is_some(), "and is right");
        let mut same = frame.clone();
        same.append(1);
        assert_eq!(same, frame, "there is no room for more");
    }
}
