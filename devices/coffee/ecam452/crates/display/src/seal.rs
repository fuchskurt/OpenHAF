//! Room for the firmware in the flash of the processor, and its seal.

/// Address of the flash.
pub const MEMORY: u32 = 0x0800_0000;

/// Bytes of a sector, the smallest part that an erase turns to `FF`.
pub const SECTOR: u32 = 0x2000;

/// Sectors of the loader, which come first.
pub const OWN_SECTORS: u32 = 4;

/// Sectors of the firmware, up to the end of the flash.
pub const SECTORS: u32 = 12;

/// Address of the firmware.
pub const FIRMWARE: u32 = MEMORY.strict_add(SECTOR.strict_mul(OWN_SECTORS));

/// Bytes of the room for the firmware, with its seal.
pub const ROOM: u32 = SECTOR.strict_mul(SECTORS);

/// Bytes that are written at once.
pub const WORD: usize = 16;

/// [`WORD`] as a distance.
pub const WORD_U32: u32 = WORD.saturating_cast();

/// Place of the seal in the room, and the length of the longest firmware.
pub const SEAL: u32 = ROOM.strict_sub(WORD_U32);

/// Shortest firmware.
pub const SHORTEST: u32 = 0x400;

/// Content of an erased word.
pub const ERASED: Word = [0xFF; WORD];

/// Last bytes of a seal.
const MARK: [u8; 4] = *b"OHD1";

/// Ends of a stack: the DTCM and the AXI SRAM, which run after a reset.
const STACKS: [[u32; 2]; 2] = [[0x2000_0008, 0x2002_0000], [0x2400_0008, 0x2410_0000]];

/// Bytes that are written at once.
pub type Word = [u8; WORD];

// The loader and the firmware are linked for these places, see both `memory.x`.
const _: () = {
    assert!(FIRMWARE == 0x0800_8000, "start of the firmware");
    assert!(SEAL == 98_288, "length of the longest firmware");
    assert!(MEMORY.strict_add(0x2_0000) == FIRMWARE.strict_add(ROOM), "end of the flash");
    assert!(WORD_U32.saturating_cast::<usize>() == WORD, "a distance has the length of a word");
};

/// What tells one firmware from another.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Label {
    /// Length, which is valid.
    length:  u32,
    /// CRC-32/MPEG-2.
    sum:     u32,
    /// Version.
    version: [u8; 3],
}

impl Label {
    /// Get the check value.
    #[inline]
    #[must_use = "the value is only read"]
    pub const fn checksum(self) -> u32 { self.sum }

    /// Read the seal, `None` without a valid one.
    #[inline]
    #[must_use = "the seal is only read"]
    pub fn from_seal(seal: Word) -> Option<Self> {
        let &[length, sum, [major, minor, patch, 0], MARK] = seal.as_chunks::<4>().0 else { return None };
        Self::new(u32::from_le_bytes(length), u32::from_le_bytes(sum), [major, minor, patch])
    }

    /// Get the length.
    #[inline]
    #[must_use = "the length is only read"]
    pub const fn length(self) -> u32 { self.length }

    /// Create a label, `None` for a length that no firmware has.
    #[inline]
    #[must_use = "the label is only made"]
    pub const fn new(length: u32, sum: u32, version: [u8; 3]) -> Option<Self> {
        if length < SHORTEST || length > SEAL || !length.is_multiple_of(WORD_U32) {
            return None;
        }
        Some(Self { length, sum, version })
    }

    /// Get the seal.
    #[inline]
    #[must_use = "the seal is only made"]
    pub fn to_seal(self) -> Word {
        let Self { length, sum, version: [major, minor, patch] } = self;
        let mut seal = [0; WORD];
        let parts = [length.to_le_bytes(), sum.to_le_bytes(), [major, minor, patch, 0], MARK];
        for (into, from) in seal.iter_mut().zip(parts.as_flattened()) {
            *into = *from;
        }
        seal
    }

    /// Get the version.
    #[inline]
    #[must_use = "the version is only read"]
    pub const fn version(self) -> [u8; 3] { self.version }
}

/// Whether a firmware of this `length` begins with a stack that the chip has
/// after a reset, and with an entry in itself.
#[inline]
#[must_use = "the firmware is only checked"]
pub fn is_startable(first: &Word, length: u32) -> bool {
    let &[stack, entry, _, _] = first.as_chunks::<4>().0 else { return false };
    let [top, reset] = [stack, entry].map(u32::from_le_bytes);
    let code = FIRMWARE.saturating_add(8)..FIRMWARE.saturating_add(length);
    STACKS.iter().any(|&[start, end]| (start..=end).contains(&top))
        && top.is_multiple_of(8)
        && code.contains(&reset)
        && !reset.is_multiple_of(2)
}

#[cfg(test)]
mod tests {
    use super::{ERASED, Label, SEAL, Word, is_startable};

    #[test]
    fn a_seal_has_the_bytes_of_the_documentation() {
        let label = Label::new(0x1_2340, 0x8899_AABB, [1, 2, 3]);
        let bytes = [0x40, 0x23, 1, 0, 0xBB, 0xAA, 0x99, 0x88, 1, 2, 3, 0, 0x4F, 0x48, 0x44, 0x31];
        assert_eq!(label.map(Label::to_seal), Some(bytes), "length, check value, version and mark");
        assert_eq!(Label::from_seal(bytes), label, "and back");
        for place in [3, 11, 12, 13, 14, 15] {
            let mut other = bytes;
            other.iter_mut().skip(place).take(1).for_each(|byte| *byte ^= 0x40);
            assert_eq!(Label::from_seal(other), None, "byte {place}");
        }
        assert_eq!(Label::from_seal(ERASED), None, "erased");
        assert_eq!(Label::from_seal([0; 16]), None, "zeros");
    }

    #[test]
    fn a_firmware_has_a_plausible_length() {
        for (length, is_valid) in [
            (0, false),
            (0x3F0, false),
            (0x400, true),
            (0x401, false),
            (0x408, false),
            (SEAL, true),
            (SEAL.strict_add(16), false),
            (u32::MAX.strict_sub(15), false),
        ] {
            assert_eq!(Label::new(length, 0, [0; 3]).is_some(), is_valid, "{length:#X}");
        }
    }

    #[test]
    fn a_firmware_begins_with_its_stack_and_its_entry() {
        for (stack, entry, is_valid) in [
            (0x2002_0000_u32, 0x0800_8009_u32, true),
            (0x2000_0008, 0x0800_83FF, true),
            (0x2410_0000, 0x0800_8101, true),
            (0x2400_0008, 0x0800_8101, true),
            (0x2000_0000, 0x0800_8101, false),
            (0x2002_0008, 0x0800_8101, false),
            (0x2400_0000, 0x0800_8101, false),
            (0x2410_0008, 0x0800_8101, false),
            (0x2001_0004, 0x0800_8101, false),
            (0x2002_0000, 0x0800_8100, false),
            (0x2002_0000, 0x0800_8007, false),
            (0x2002_0000, 0x0800_8401, false),
            (0x2002_0000, 0x0800_0101, false),
            (0x2002_0000, 0x2400_0101, false),
            (u32::MAX, u32::MAX, false),
        ] {
            let mut first: Word = ERASED;
            let words = [stack, entry].map(u32::to_le_bytes);
            first.iter_mut().zip(words.as_flattened()).for_each(|(into, from)| *into = *from);
            assert_eq!(is_startable(&first, 0x400), is_valid, "{stack:#X}, {entry:#X}");
        }
    }
}
