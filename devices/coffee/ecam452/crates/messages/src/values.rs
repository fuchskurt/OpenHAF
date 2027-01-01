//! Changed values that the power board sends by itself.

use core::iter;

/// Most bytes of a message.
pub const ROOM: usize = 180;
/// Bytes of a record before its values: number of the first one, and count.
const HEAD: usize = 3;
/// Bytes of a value.
const WORD: usize = 4;

/// Content of a message: records with a number, a count and that many values.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Values {
    /// Memory, 0 behind the end.
    bytes:  [u8; ROOM],
    /// Number of used bytes.
    length: usize,
}

impl Values {
    /// Add the `values` from the number `first` on. Returns whether they found
    /// room. Nothing is added otherwise.
    #[inline]
    #[must_use = "values without room need another message"]
    pub fn add<I>(&mut self, first: u16, values: I) -> bool
    where
        I: ExactSizeIterator<Item = u32>,
    {
        let count = values.len();
        let end = self.length.saturating_add(HEAD).saturating_add(count.saturating_mul(WORD));
        let Ok(told) = u8::try_from(count) else { return false };
        let Some(place) = self.bytes.get_mut(self.length..end) else { return false };
        let [low, high] = first.to_le_bytes();
        let bytes = [low, high, told].into_iter().chain(values.flat_map(u32::to_le_bytes));
        place.iter_mut().zip(bytes).for_each(|(into, byte)| *into = byte);
        self.length = end;
        true
    }

    /// Get the bytes.
    #[inline]
    #[must_use = "the bytes are only read"]
    pub fn as_slice(&self) -> &[u8] { self.bytes.get(..self.length).unwrap_or_default() }

    /// Create without a value, a message that only asks for its
    /// acknowledgement.
    #[inline]
    #[must_use = "the message is only made"]
    pub const fn new() -> Self { Self { bytes: [0; ROOM], length: 0 } }
}

impl Default for Values {
    #[inline]
    fn default() -> Self { Self::new() }
}

/// Get each value of `content` with its number, up to the first incomplete
/// record.
#[inline]
pub fn read(content: &[u8]) -> impl Iterator<Item = (u16, u32)> {
    let mut rest = content;
    let records = iter::from_fn(move || {
        let (&[low, high, count], tail) = rest.split_first_chunk::<HEAD>()?;
        let (values, next) = tail.split_at_checked(usize::from(count).saturating_mul(WORD))?;
        rest = next;
        Some((u16::from_le_bytes([low, high]), values))
    });
    records.flat_map(|(first, values)| {
        (first..).zip(values.as_chunks::<WORD>().0.iter().map(|&bytes| u32::from_le_bytes(bytes)))
    })
}

#[cfg(test)]
mod tests {
    use super::{Values, read};
    use alloc::vec::Vec;
    use core::iter;

    #[test]
    fn records_go_both_ways() {
        let mut message = Values::new();
        assert!(message.as_slice().is_empty(), "nothing yet");
        assert!(message.add(9_000, iter::once(0x0102_0304)), "a value");
        assert!(message.add(12, [1; 12].into_iter()), "a group");
        assert_eq!(message.as_slice().get(..7), Some(&[0x28, 0x23, 1, 4, 3, 2, 1][..]), "the first record");
        let found: Vec<_> = read(message.as_slice()).collect();
        let expected: Vec<_> = iter::once((9_000, 0x0102_0304)).chain((12..24).zip([1; 12])).collect();
        assert_eq!(found, expected, "both records");
    }

    #[test]
    fn a_full_message_takes_no_more() {
        let mut message = Values::new();
        let group = || [7_u32; 12].into_iter();
        assert!(message.add(0, group()) && message.add(12, group()) && message.add(24, group()), "three groups");
        let before = message;
        assert!(!message.add(36, group()), "51 of 27 bytes");
        assert_eq!(message, before, "nothing of it is there");
        assert!(message.add(1_000, [1; 6].into_iter()), "27 bytes fill it");
        assert_eq!(message.as_slice().len(), 180, "all bytes");
    }

    #[test]
    fn an_incomplete_record_ends_the_message() {
        assert_eq!(read(&[1, 0, 1, 9, 0, 0, 0, 2, 0, 1, 9]).collect::<Vec<_>>(), [(1, 9)], "the whole one");
        assert_eq!(read(&[1, 0]).count(), 0, "no record");
    }
}
