//! Unpacking of a block of LZ4.

/// Shortest copy.
const SHORTEST: usize = 4;

/// Reader of a packed block.
struct Reader<'block>(&'block [u8]);

impl<'block> Reader<'block> {
    /// Take one byte.
    fn byte(&mut self) -> Option<u8> {
        let (&first, rest) = self.0.split_first()?;
        self.0 = rest;
        Some(first)
    }

    /// Get a length that begins with four bits.
    fn length(&mut self, begin: u8) -> Option<usize> {
        let mut length = usize::from(begin);
        if begin == 15 {
            loop {
                let more = self.byte()?;
                length = length.checked_add(more.into())?;
                if more != u8::MAX {
                    break;
                }
            }
        }
        Some(length)
    }

    /// Take `count` bytes.
    fn take(&mut self, count: usize) -> Option<&'block [u8]> {
        let (own, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(own)
    }
}

/// Unpack a block, which has to fill all of `into`. `None` for a damaged one.
#[inline]
pub fn unpack(packed: &[u8], into: &mut [u8]) -> Option<()> {
    let mut reader = Reader(packed);
    let mut place = 0_usize;
    loop {
        let token = reader.byte()?;
        let literals = reader.length(token.wrapping_shr(4))?;
        let end = place.checked_add(literals)?;
        into.get_mut(place..end)?.copy_from_slice(reader.take(literals)?);
        place = end;
        if reader.0.is_empty() {
            return (place == into.len()).then_some(());
        }
        let distance = usize::from(u16::from_le_bytes([reader.byte()?, reader.byte()?]));
        let length = reader.length(token & 0x0F)?.checked_add(SHORTEST)?;
        place = repeat(into, place, distance, length)?;
    }
}

/// Copy `length` bytes from `distance` before `place`, and get the next place.
/// A copy can contain its own begin.
fn repeat(into: &mut [u8], place: usize, distance: usize, length: usize) -> Option<usize> {
    let from = place.checked_sub(distance).filter(|_| distance > 0)?;
    let end = place.checked_add(length).filter(|&last| last <= into.len())?;
    let mut next = place;
    while next < end {
        // All that is there since `from` repeats, so each part is twice as
        // long.
        let part = next.checked_sub(from)?.min(end.checked_sub(next)?);
        into.copy_within(from..from.checked_add(part)?, next);
        next = next.checked_add(part)?;
    }
    Some(end)
}

#[cfg(test)]
mod tests {
    use super::unpack;

    /// Unpack into `LENGTH` bytes.
    fn unpacked<const LENGTH: usize>(packed: &[u8]) -> Option<[u8; LENGTH]> {
        let mut into = [0; LENGTH];
        unpack(packed, &mut into).map(|()| into)
    }

    #[test]
    fn a_block_has_literals_and_copies() {
        assert_eq!(unpacked(&[0x30, 1, 2, 3]), Some([1, 2, 3]), "literals");
        assert_eq!(unpacked(&[0x22, 7, 8, 2, 0, 0x10, 9]), Some([7, 8, 7, 8, 7, 8, 7, 8, 9]), "a copy of itself");
        assert_eq!(unpacked(&[0x1F, 5, 1, 0, 255, 1, 0x00]), Some([5; 276]), "a long run");
        assert_eq!(unpacked(&[0x31, 1, 2, 3, 3, 0, 0x00]), Some([1, 2, 3, 1, 2, 3, 1, 2]), "a copy with an end");
    }

    #[test]
    fn a_damaged_block_changes_nothing_behind_the_memory() {
        for packed in [
            &[][..],
            &[0x30, 1, 2],
            &[0x40, 1, 2, 3, 4],
            &[0x10, 1, 0, 0, 0x00],
            &[0x10, 1, 2, 0, 0x00],
            &[0x1F, 1, 1, 0, 255, 255],
            &[0x10, 1, 1],
            &[0xF0, 255],
            &[0x20, 1, 2],
        ] {
            assert_eq!(unpacked::<3>(packed), None, "{packed:X?}");
        }
        for length in 0..=255_u8 {
            let _may_fail = unpacked::<64>(&[length, 1, 2, 3, 4, 1, 0, length, 2, 0, 9]);
        }
    }
}
