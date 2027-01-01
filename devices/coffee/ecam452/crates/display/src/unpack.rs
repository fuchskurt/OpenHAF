//! Unpacking of the firmware that the starter has: LZMA without a head and
//! without an end mark, with lc 0, lp 1 and pb 1.

use crate::checksum::{Resume, START};

/// Bytes before the packed ones: length and CRC-32/MPEG-2 of the firmware.
pub const HEAD: usize = 8;

/// Kinds of a place.
const PLACES: usize = 2;

/// States of the last steps.
const STATES: usize = 12;

/// Bits of a chance.
const SCALE: u32 = 11;

/// Chance of a half.
const HALF: u16 = 1_024;

/// Steps in which a chance follows the bits.
const SPEED: u32 = 5;

/// Least range before the next byte is read.
const LEAST: u32 = 0x100_0000;

/// Shortest copy.
const SHORTEST: usize = 2;

/// Chance that a bit is 0.
type Chance = u16;

/// Reader of the bits.
struct Bits<'packed> {
    /// Packed bytes that are left.
    bytes: &'packed [u8],
    /// Place in the range.
    code:  u32,
    /// Range.
    range: u32,
}

impl<'packed> Bits<'packed> {
    /// Get the next bit, and adapt its chance.
    fn bit(&mut self, chance: &mut Chance) -> Option<bool> {
        let bound = self.range.wrapping_shr(SCALE).wrapping_mul((*chance).into());
        let is_set = self.code >= bound;
        if is_set {
            self.range = self.range.wrapping_sub(bound);
            self.code = self.code.wrapping_sub(bound);
            *chance = chance.wrapping_sub(chance.wrapping_shr(SPEED));
        } else {
            self.range = bound;
            *chance = chance.wrapping_add(2_048_u16.wrapping_sub(*chance).wrapping_shr(SPEED));
        }
        self.fill()?;
        Some(is_set)
    }

    /// Read a byte if the range has become small.
    fn fill(&mut self) -> Option<()> {
        if self.range < LEAST {
            let (&first, rest) = self.bytes.split_first()?;
            self.bytes = rest;
            self.range = self.range.wrapping_shl(8);
            self.code = self.code.wrapping_shl(8) | u32::from(first);
        }
        Some(())
    }

    /// Begin with the first bytes.
    fn new(packed: &'packed [u8]) -> Option<Self> {
        let (&[0, first @ ..], bytes) = packed.split_first_chunk::<5>()? else { return None };
        Some(Self { bytes, code: u32::from_be_bytes(first), range: u32::MAX })
    }

    /// Get this many bits without a chance, the highest one first.
    fn plain(&mut self, count: u32) -> Option<usize> {
        let mut value = 0_usize;
        for _ in 0..count {
            self.range = self.range.wrapping_shr(1);
            let is_set = self.code >= self.range;
            if is_set {
                self.code = self.code.wrapping_sub(self.range);
            }
            self.fill()?;
            value = value.wrapping_shl(1) | usize::from(is_set);
        }
        Some(value)
    }

    /// Get a number whose lowest bit comes first.
    fn reverse(&mut self, chances: &mut [Chance], count: u32) -> Option<usize> {
        let (mut node, mut value) = (1_usize, 0_usize);
        for shift in 0..count {
            let bit = usize::from(self.bit(chances.get_mut(node)?)?);
            node = node.wrapping_shl(1) | bit;
            value |= bit.wrapping_shl(shift);
        }
        Some(value)
    }

    /// Get a number whose highest bit comes first. The chances have a place for
    /// each begin of it.
    fn tree(&mut self, chances: &mut [Chance]) -> Option<usize> {
        let mut node = 1_usize;
        while node < chances.len() {
            node = node.wrapping_shl(1) | usize::from(self.bit(chances.get_mut(node)?)?);
        }
        Some(node.wrapping_sub(chances.len()))
    }
}

/// Chances of a length.
struct Lengths {
    /// Long ones.
    high:   [Chance; 256],
    /// Whether it is not short, and then whether it is long.
    kind:   [Chance; 2],
    /// Short ones.
    low:    [[Chance; 8]; PLACES],
    /// Middle ones.
    middle: [[Chance; 8]; PLACES],
}

impl Lengths {
    /// Get a length above the shortest one.
    fn get(&mut self, bits: &mut Bits<'_>, place: usize) -> Option<usize> {
        let [ref mut first, ref mut second] = self.kind;
        if !bits.bit(first)? {
            return bits.tree(self.low.get_mut(place)?);
        }
        if !bits.bit(second)? {
            return bits.tree(self.middle.get_mut(place)?)?.checked_add(8);
        }
        bits.tree(&mut self.high)?.checked_add(16)
    }

    /// Create them with even chances.
    const fn new() -> Self {
        Self { high: [HALF; 256], kind: [HALF; 2], low: [[HALF; 8]; PLACES], middle: [[HALF; 8]; PLACES] }
    }
}

/// Chances of all numbers.
pub struct Chances {
    /// Lowest bits of a far distance.
    align:    [Chance; 16],
    /// Whether a step is a copy.
    copies:   [[Chance; PLACES]; STATES],
    /// Kinds of a copy: with a last distance, not the last one, not the one
    /// before it, and not the third one.
    kinds:    [[Chance; 4]; STATES],
    /// Lengths of a copy, and of one with a last distance.
    lengths:  [Lengths; 2],
    /// Literals for each kind of a place, each after none, or a bit 0 or 1 at
    /// the last distance.
    literals: [[Chance; 0x300]; PLACES],
    /// Whether a copy with the last distance has more than one byte.
    long:     [[Chance; PLACES]; STATES],
    /// Lower bits of a near distance.
    near:     [[Chance; 32]; 10],
    /// Size of a distance for each short length.
    sizes:    [[Chance; 64]; 4],
}

impl Chances {
    /// Create them with even chances.
    #[inline]
    #[must_use = "the chances are only made"]
    pub const fn new() -> Self {
        Self {
            align:    [HALF; 16],
            copies:   [[HALF; PLACES]; STATES],
            kinds:    [[HALF; 4]; STATES],
            lengths:  [const { Lengths::new() }; 2],
            literals: [[HALF; 0x300]; PLACES],
            long:     [[HALF; PLACES]; STATES],
            near:     [[HALF; 32]; 10],
            sizes:    [[HALF; 64]; 4],
        }
    }
}

impl Default for Chances {
    #[inline]
    fn default() -> Self { Self::new() }
}

/// What the last steps were, which the next one depends on.
#[derive(Clone, Copy)]
struct State(usize);

impl State {
    /// Whether the last step was a literal.
    const fn is_literal(self) -> bool { self.0 < 7 }

    /// Get the state after a copy, whose numbers are for one after a literal
    /// and after another copy.
    const fn with_copy(self, after_literal: usize, after_copy: usize) -> Self {
        Self(if self.is_literal() { after_literal } else { after_copy })
    }

    /// Get the state after a literal.
    const fn with_literal(self) -> Self {
        Self(match self.0 {
            0..4 => 0,
            4..10 => self.0.wrapping_sub(3),
            _ => self.0.wrapping_sub(6),
        })
    }
}

/// Copy `length` bytes from `distance` and 1 before `place`, and get the next
/// place. A copy can contain its own begin.
fn copy(into: &mut [u8], place: usize, distance: usize, length: usize) -> Option<usize> {
    let from = place.checked_sub(distance.checked_add(1)?)?;
    let end = place.checked_add(length)?;
    for (source, target) in (from..).zip(place..end) {
        let byte = *into.get(source)?;
        *into.get_mut(target)? = byte;
    }
    Some(end)
}

/// Get the distance of a copy with this `length` above the shortest one.
fn distance(bits: &mut Bits<'_>, chances: &mut Chances, length: usize) -> Option<usize> {
    let slot = bits.tree(chances.sizes.get_mut(length.min(3))?)?;
    let count = match slot.checked_sub(4) {
        None => return Some(slot),
        Some(_) => slot.wrapping_shr(1).wrapping_sub(1).saturating_cast::<u32>(),
    };
    let begin = (2 | slot & 1).wrapping_shl(count);
    let rest = if let Some(near) = chances.near.get_mut(slot.wrapping_sub(4)) {
        bits.reverse(near, count)?
    } else {
        let high = bits.plain(count.checked_sub(4)?)?.wrapping_shl(4);
        high | bits.reverse(&mut chances.align, 4)?
    };
    begin.checked_add(rest)
}

/// Get a literal. After a copy it is mostly another one than the byte at the
/// last distance, the `old` one.
fn literal(bits: &mut Bits<'_>, chances: &mut [Chance; 0x300], old: Option<u8>) -> Option<u8> {
    let mut node = 1_usize;
    let mut other = old.map_or(0, usize::from);
    let mut group = if old.is_some() { 0x100 } else { 0 };
    while node < 0x100 {
        other = other.wrapping_shl(1);
        let expected = other & group;
        let place = group.wrapping_add(expected).wrapping_add(node);
        let bit = bits.bit(chances.get_mut(place)?)?;
        group &= if bit { expected } else { !expected };
        node = node.wrapping_shl(1) | usize::from(bit);
    }
    u8::try_from(node.wrapping_sub(0x100)).ok()
}

/// Unpack the `packed` firmware behind its [`HEAD`], and get it. `None` if it
/// is damaged or has no room. The `chances` are those of a start.
#[inline]
pub fn unpack<'into>(
    packed: &[u8],
    into: &'into mut [u8],
    chances: &mut Chances,
    checksum: &mut dyn Resume,
) -> Option<&'into [u8]> {
    let (&[l0, l1, l2, l3, s0, s1, s2, s3], rest) = packed.split_first_chunk::<HEAD>()?;
    let length = u32::from_le_bytes([l0, l1, l2, l3]).saturating_cast::<usize>();
    let firmware = into.get_mut(..length)?;
    fill(&mut Bits::new(rest)?, firmware, chances)?;
    (checksum.resume(START, firmware) == u32::from_le_bytes([s0, s1, s2, s3])).then_some(firmware)
}

/// Fill all of `into`.
fn fill(bits: &mut Bits<'_>, into: &mut [u8], chances: &mut Chances) -> Option<()> {
    let mut last = [0_usize; 4];
    let mut state = State(0);
    let mut place = 0_usize;
    while place < into.len() {
        let kind = place & 1;
        if !bits.bit(chances.copies.get_mut(state.0)?.get_mut(kind)?)? {
            let [near, ..] = last;
            let old = if state.is_literal() { None } else { into.get(place.checked_sub(near.checked_add(1)?)?) };
            *into.get_mut(place)? = literal(bits, chances.literals.get_mut(kind)?, old.copied())?;
            state = state.with_literal();
            place = place.checked_add(1)?;
            continue;
        }
        let [ref mut is_last, ref mut is_older, ref mut is_third, ref mut is_fourth] =
            *chances.kinds.get_mut(state.0)?;
        let length = if bits.bit(is_last)? {
            if bits.bit(is_older)? {
                let [first, second, third, fourth] = last;
                last = if !bits.bit(is_third)? {
                    [second, first, third, fourth]
                } else if !bits.bit(is_fourth)? {
                    [third, first, second, fourth]
                } else {
                    [fourth, first, second, third]
                };
            } else if !bits.bit(chances.long.get_mut(state.0)?.get_mut(kind)?)? {
                let [near, ..] = last;
                state = state.with_copy(9, 11);
                place = copy(into, place, near, 1)?;
                continue;
            } else {
                // The last distance stays.
            }
            state = state.with_copy(8, 11);
            let [_, ref mut repeated] = chances.lengths;
            repeated.get(bits, kind)?
        } else {
            state = state.with_copy(7, 10);
            let [ref mut usual, _] = chances.lengths;
            let length = usual.get(bits, kind)?;
            let [first, second, third, _] = last;
            last = [distance(bits, chances, length)?, first, second, third];
            length
        };
        let [near, ..] = last;
        place = copy(into, place, near, length.checked_add(SHORTEST)?)?;
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::{Chances, unpack};
    use alloc::vec::Vec;
    use ecam_model::checksum::{Checksum as _, Software};

    /// Put the head before packed bytes.
    fn file(packed: &[u8], content: &[u8]) -> Vec<u8> {
        let length = u32::try_from(content.len()).unwrap_or_default();
        [&length.to_le_bytes(), &Software.crc32(content).to_le_bytes(), packed].concat()
    }

    #[test]
    fn a_packed_text_comes_back() {
        let packed = [0, 0x30, 0x98, 0x89, 0x11, 0x5A, 0x50, 0xFB, 0x74, 0xFF, 0xFF, 0xFD, 0xBE, 0xB0, 0];
        let content = b"abcabcabcabc".repeat(5);
        let own = file(&packed, &content);
        let mut into = [0xAA; 64];
        let got = unpack(&own, &mut into, &mut Chances::new(), &mut Software);
        assert_eq!(got, Some(content.as_slice()), "the text");
        assert_eq!(into.get(60..), Some(&[0xAA; 4][..]), "nothing behind it");
        assert_eq!(unpack(&own, &mut [0; 59], &mut Chances::new(), &mut Software), None, "without room");
    }

    #[test]
    fn a_damaged_one_is_found() {
        let packed = [0, 0x30, 0x98, 0x89, 0x11, 0x5A, 0x50, 0xFB, 0x74, 0xFF, 0xFF, 0xFD, 0xBE, 0xB0, 0];
        let content = b"abcabcabcabc".repeat(5);
        let own = file(&packed, &content);
        for place in 0..own.len() {
            for bit in 0..8_u32 {
                let mut other = own.clone();
                other.iter_mut().skip(place).take(1).for_each(|byte| *byte ^= 1_u8.strict_shl(bit));
                let mut into = [0; 64];
                let got = unpack(&other, &mut into, &mut Chances::new(), &mut Software);
                // The last bits of the packed bytes mean nothing.
                assert!(got.is_none_or(|all| all == content), "bit {bit} of {place}");
            }
        }
        for length in 0..12 {
            let short = own.get(..length).unwrap_or_default();
            assert_eq!(unpack(short, &mut [0; 64], &mut Chances::new(), &mut Software), None, "{length} bytes");
        }
    }
}
