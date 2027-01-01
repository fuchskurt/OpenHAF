//! Packed sector that arrives in parts.

use crate::{
    lz4,
    sector::{Content, LENGTH, Sector},
};
use ecam_model::checksum::Checksum;

/// Memory for one packed sector.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Inbox {
    /// Bytes that came.
    bytes:  Content,
    /// Number of bytes without a gap from the first one on.
    length: usize,
    /// Sector that they are for.
    sector: Option<Sector>,
}

impl Inbox {
    /// Forget all bytes.
    #[inline]
    pub const fn clear(&mut self) {
        self.length = 0;
        self.sector = None;
    }

    /// Create an empty one.
    #[inline]
    #[must_use = "the inbox is only made"]
    pub const fn new() -> Self { Self { bytes: [0; LENGTH], length: 0, sector: None } }

    /// Unpack the sector from its first `length` bytes `into` the memory for
    /// the flash. A sector that LZ4 makes longer comes as it is. Returns
    /// whether it is whole and has the check value `sum`.
    #[inline]
    #[must_use = "only a whole sector may be written"]
    pub fn unpack(
        &self,
        sector: Sector,
        length: usize,
        sum: u32,
        into: &mut Content,
        checksum: &mut dyn Checksum,
    ) -> bool {
        let Some(packed) = self.bytes.get(..length).filter(|_| self.sector == Some(sector) && self.length == length)
        else {
            return false;
        };
        let is_unpacked = if length == LENGTH {
            into.copy_from_slice(packed);
            true
        } else {
            lz4::unpack(packed, into).is_some()
        };
        is_unpacked && checksum.crc32(into) == sum
    }

    /// Keep `part` at its `offset`. A new sector, and an offset of 0, begin
    /// anew. Returns whether it has come before or follows the last one.
    #[inline]
    #[must_use = "a part with a gap has to come again"]
    pub fn write(&mut self, sector: Sector, offset: usize, part: &[u8]) -> bool {
        if self.sector != Some(sector) || offset == 0 {
            self.sector = Some(sector);
            self.length = 0;
        }
        let end = offset.saturating_add(part.len());
        if offset > self.length {
            return false;
        }
        let Some(into) = self.bytes.get_mut(offset..end) else { return false };
        into.copy_from_slice(part);
        self.length = self.length.max(end);
        true
    }
}

impl Default for Inbox {
    #[inline]
    fn default() -> Self { Self::new() }
}

#[cfg(test)]
mod tests {
    use super::Inbox;
    use crate::sector::{LENGTH, Sector};
    use ecam_model::checksum::{Checksum as _, Software};

    /// Packed sector of sevens: a literal, a run of 4090 and five literals.
    fn sevens() -> [u8; 27] {
        let mut packed = [u8::MAX; 27];
        for (into, byte) in packed.iter_mut().zip([0x1F, 7, 1, 0]) {
            *into = byte;
        }
        // 4 + 15 + 15 * 255 + 246 = 4090.
        for (into, byte) in packed.iter_mut().skip(19).zip([246, 0x50, 7, 7, 7, 7, 7]) {
            *into = byte;
        }
        packed
    }

    #[test]
    fn a_sector_comes_in_parts_and_twice() {
        let packed = sevens();
        let used = packed.get(..26).unwrap_or_default();
        let sum = Software.crc32(&[7; LENGTH]);
        let (first, second) = used.split_at(10);
        let mut inbox = Inbox::new();
        let mut content = [0; LENGTH];
        assert!(!inbox.write(Sector::FIRST, 10, second), "a gap");
        for (offset, part) in [(0, first), (10, second), (10, second)] {
            assert!(inbox.write(Sector::FIRST, offset, part), "{offset}");
        }
        assert!(!inbox.unpack(Sector::FIRST, 25, sum, &mut content, &mut Software), "another length");
        assert!(!inbox.unpack(Sector::FIRST, 26, 0, &mut content, &mut Software), "another check value");
        let other = Sector::new(1).unwrap_or(Sector::FIRST);
        assert!(!inbox.unpack(other, 26, sum, &mut content, &mut Software), "another sector");
        assert!(inbox.unpack(Sector::FIRST, 26, sum, &mut content, &mut Software), "whole");
        assert_eq!(content, [7; LENGTH], "the content");
        inbox.clear();
        assert!(!inbox.unpack(Sector::FIRST, 26, sum, &mut content, &mut Software), "nothing is left");
    }

    #[test]
    fn a_sector_that_cannot_be_packed_comes_as_it_is() {
        let mut inbox = Inbox::new();
        let mut content = [0; LENGTH];
        for offset in (0..LENGTH).step_by(128) {
            assert!(inbox.write(Sector::FIRST, offset, &[0xA5; 128]), "{offset}");
        }
        assert!(!inbox.write(Sector::FIRST, LENGTH, &[1]), "behind the end");
        let sum = Software.crc32(&[0xA5; LENGTH]);
        assert!(inbox.unpack(Sector::FIRST, LENGTH, sum, &mut content, &mut Software), "whole");
    }
}
