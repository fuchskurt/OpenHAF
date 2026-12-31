//! Pages of the EEPROM, each with a group of parameters, and their places.

use crate::{
    parameters::Parameters,
    table::{FIRST_GROUPS, GROUPS, group},
};
use ecam_model::checksum::Checksum;

/// Number of bytes of a page. No write crosses its end.
pub const PAGE_LENGTH: usize = 32;

/// Number of bytes of the EEPROM.
pub(crate) const SIZE: u16 = 4_096;

/// Number of pages of the EEPROM.
const PAGES: u8 = 128;

/// Distance between two pages that are written one after the other. It has no
/// common divisor with their number, so that each page gets its turn.
const STRIDE: u8 = 65;

/// Number of bytes behind the head.
const DATA: usize = 24;

/// Bits of the head for the number of the group. The rest is the sequence.
const GROUP_BITS: u32 = 6;

/// Bits of the head for the format, above the number of the group.
const FORMAT_BITS: u32 = 2;

/// Version of the format.
const FORMAT: u32 = 1;

/// Largest sequence.
const LAST: u32 = u32::MAX.strict_shr(GROUP_BITS.strict_add(FORMAT_BITS));

/// Bytes for one page of the EEPROM.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Page {
    /// Address of the first byte.
    address: u16,
    /// Head, values and check value.
    bytes:   [u8; PAGE_LENGTH],
}

impl Page {
    /// Get the address of the first byte.
    #[inline]
    #[must_use = "the address is only read"]
    pub const fn address(&self) -> u16 { self.address }

    /// Get the same page for another `place`.
    pub(crate) fn at(self, place: u8) -> Self { Self { address: address(place), ..self } }

    /// Get the bytes.
    #[inline]
    #[must_use = "the bytes are only read"]
    pub const fn bytes(&self) -> &[u8; PAGE_LENGTH] { &self.bytes }

    /// Create the page at `place` with the values of a group.
    pub(crate) fn new<C>(place: u8, stamp: Stamp, parameters: &Parameters, checksum: &mut C) -> Self
    where
        C: Checksum,
    {
        let mut data = [0; DATA];
        if let Some(span) = group(stamp.group) {
            parameters.store(span, &mut data);
        }
        let mut bytes = [0; PAGE_LENGTH];
        let head = stamp.head().to_le_bytes();
        for (into, byte) in bytes.iter_mut().zip(head.into_iter().chain(data)) {
            *into = byte;
        }
        if let Some((body, check)) = bytes.split_last_chunk_mut::<4>() {
            *check = checksum.crc32(body).to_le_bytes();
        }
        Self { address: address(place), bytes }
    }
}

/// Which values a page has. Of a group the pages with the largest sequence are
/// the current ones.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Stamp {
    /// Number of the group.
    pub group:    u8,
    /// Number of the change.
    pub sequence: u32,
}

impl Stamp {
    /// Get the first bytes of the page.
    fn head(self) -> u32 {
        let format = FORMAT.wrapping_shl(GROUP_BITS);
        self.sequence.wrapping_shl(GROUP_BITS.saturating_add(FORMAT_BITS)) | format | u32::from(self.group)
    }

    /// Get the stamp and the values of an undamaged page.
    pub fn read<'bytes, C>(bytes: &'bytes [u8; PAGE_LENGTH], checksum: &mut C) -> Option<(Self, &'bytes [u8])>
    where
        C: Checksum,
    {
        let (body, check) = bytes.split_last_chunk::<4>()?;
        let (start, data) = body.split_first_chunk::<4>()?;
        let head = u32::from_le_bytes(*start);
        let stamp = Self {
            group:    (head & 0x3F).saturating_cast(),
            sequence: head.wrapping_shr(GROUP_BITS.saturating_add(FORMAT_BITS)),
        };
        let is_valid = stamp.head() == head
            && usize::from(stamp.group) < GROUPS
            && checksum.crc32(body) == u32::from_le_bytes(*check);
        is_valid.then_some((stamp, data))
    }
}

/// Places of the current values of a group.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Holder {
    /// Whether the second page has the same sequence.
    is_twice: bool,
    /// Two pages that nothing overwrites, the newest one first.
    places:   [Option<u8>; 2],
    /// Sequence of the newest page.
    sequence: u32,
}

impl Holder {
    /// Group without a page.
    const NONE: Self = Self { is_twice: false, places: [None; 2], sequence: 0 };
}

/// How often the EEPROM has the current values of a group.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Copies {
    /// Not at all.
    None,
    /// Once.
    One,
    /// Twice.
    Two,
}

/// Where the EEPROM has which values.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Map {
    /// Last written page.
    cursor:   u8,
    /// Places of all groups.
    holders:  [Holder; GROUPS],
    /// Largest sequence.
    sequence: u32,
}

impl Map {
    /// Get how often the current values of each group exist.
    pub(crate) fn copies(&self) -> [Copies; GROUPS] {
        self.holders.map(|holder| match holder {
            Holder { is_twice: _, places: [None, _], sequence: _ } => Copies::None,
            Holder { is_twice: true, places: _, sequence: _ } => Copies::Two,
            Holder { is_twice: false, places: _, sequence: _ } => Copies::One,
        })
    }

    /// Notice a page that was found at `place`, and get whether it is the
    /// newest one of its group so far.
    pub(crate) fn find(&mut self, place: u8, stamp: Stamp) -> bool {
        if stamp.sequence > self.sequence {
            self.sequence = stamp.sequence;
            self.cursor = place;
        }
        let Some(holder) = self.holders.get_mut(usize::from(stamp.group)) else { return false };
        let [first, second] = holder.places;
        if first.is_none() || stamp.sequence > holder.sequence {
            *holder = Holder { is_twice: false, places: [Some(place), first], sequence: stamp.sequence };
            return true;
        }
        if stamp.sequence == holder.sequence && (second.is_none() || !holder.is_twice) {
            holder.places = [first, Some(place)];
            holder.is_twice = true;
        }
        false
    }

    /// Whether one of the first groups has no page.
    pub(crate) fn is_partial(&self) -> bool {
        self.holders.iter().take(FIRST_GROUPS).any(|holder| holder.places.starts_with(&[None]))
    }

    /// Notice that the page at `place` was written and read back.
    pub(crate) fn keep(&mut self, place: u8, stamp: Stamp) {
        let Some(holder) = self.holders.get_mut(usize::from(stamp.group)) else { return };
        let [first, _] = holder.places;
        let is_twice = first.is_some() && stamp.sequence == holder.sequence;
        *holder = Holder { is_twice, places: [Some(place), first], sequence: stamp.sequence };
    }

    /// Get the stamp for the values of `group`, a new one unless they exist
    /// once. `None` if there is no further sequence.
    pub(crate) fn stamp(&mut self, group: u8, copies: Copies) -> Option<Stamp> {
        if copies == Copies::One {
            let holder = self.holders.get(usize::from(group))?;
            return Some(Stamp { group, sequence: holder.sequence });
        }
        self.sequence = self.sequence.checked_add(1).filter(|&next| next <= LAST)?;
        Some(Stamp { group, sequence: self.sequence })
    }

    /// Get the next page without current values.
    pub(crate) fn vacancy(&mut self) -> Option<u8> {
        for _ in 0..PAGES {
            // nonzero: a constant.
            self.cursor = self.cursor.wrapping_add(STRIDE).wrapping_rem(PAGES);
            let place = Some(self.cursor);
            let is_held = self.holders.iter().any(|holder| holder.places.contains(&place));
            if !is_held {
                return place;
            }
        }
        None
    }
}

impl Default for Map {
    #[inline]
    fn default() -> Self { Self { cursor: 0, holders: [Holder::NONE; GROUPS], sequence: 0 } }
}

/// Get the address of the page at `place`.
pub(crate) fn address(place: u8) -> u16 { u16::from(place).saturating_mul(PAGE_LENGTH.saturating_cast()) }
