//! Index of the pictures, the first sectors of the flash.

use crate::{
    part::Part,
    sector::{LENGTH, LENGTH_U32, Sector},
};
use core::iter;
use ecam_model::checksum::Checksum;

/// Sectors of the index.
pub const SECTORS: u16 = 8;

/// Bytes of the index.
pub const ROOM: usize = LENGTH.strict_mul(8);

/// Bytes of the flash.
const FLASH: u32 = 0x100_0000;

/// Bytes of the head and of an entry.
const ENTRY: usize = 32;

/// Most entries.
pub const MOST: usize = ROOM.strict_div(ENTRY).strict_sub(1);

/// Mark of an index.
const MAGIC: [u8; 4] = *b"OHP1";

/// Bytes of the head or of an entry.
pub type Bytes = [u8; ENTRY];

/// How the bytes of a part are to be read.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Format {
    /// Colours as B, G, R and alpha, not multiplied with alpha, then a byte for
    /// each point.
    Colours = 0,
    /// Colours that are multiplied with alpha, otherwise the same.
    Light   = 1,
    /// Alpha with 4 bits, the first point in the low ones.
    Mask    = 2,
    /// Alpha with 8 bits.
    Haze    = 3,
    /// Depth of each point.
    Depth   = 4,
    /// Table of the characters, then their masks.
    Font    = 5,
    /// Program for the RAM.
    Program = 6,
    /// Bytes with a meaning of their own.
    Table   = 7,
}

impl Format {
    /// Read the byte.
    const fn from_byte(byte: u8) -> Option<Self> {
        Some(match byte {
            0 => Self::Colours,
            1 => Self::Light,
            2 => Self::Mask,
            3 => Self::Haze,
            4 => Self::Depth,
            5 => Self::Font,
            6 => Self::Program,
            7 => Self::Table,
            _ => return None,
        })
    }
}

/// Part in the flash.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Entry {
    /// Colours of a table, 0 for a part without one.
    pub colours: u16,
    /// Pictures of a loop, one behind the other.
    pub count:   u16,
    /// Format.
    pub format:  Format,
    /// Height of a picture in points of the display.
    pub height:  u16,
    /// Length in bytes.
    pub length:  u32,
    /// Part.
    pub part:    Part,
    /// Distance of the first byte from the begin of the flash.
    pub place:   u32,
    /// CRC-32/MPEG-2.
    pub sum:     u32,
    /// Width of a picture in points of the display.
    pub width:   u16,
    /// Distance from the left where it is drawn, if it has a fixed place.
    pub x:       i16,
    /// Distance from the top.
    pub y:       i16,
}

impl Entry {
    /// Whether the length is that of the colours and points.
    fn fits(&self) -> bool {
        // Each line of the memory is a column of the display.
        let line = match self.format {
            Format::Colours | Format::Depth | Format::Haze | Format::Light => self.height,
            Format::Mask => self.height.div_ceil(2),
            Format::Font | Format::Program | Format::Table => return self.length > 0,
        };
        let points = u64::from(line).saturating_mul(self.width.into()).saturating_mul(self.count.into());
        let colours = u64::from(self.colours).saturating_mul(4);
        let has_colours = matches!(self.format, Format::Colours | Format::Light);
        points > 0
            && has_colours == (self.colours > 0)
            && self.colours <= 256
            && points.saturating_add(colours) == self.length.into()
    }

    /// Read an entry, `None` for an unknown format, a place outside of the
    /// flash behind the index, or a length that does not fit to the size.
    fn from_bytes(bytes: &Bytes) -> Option<Self> {
        let &[part, [format, 0], p0, p1, l0, l1, s0, s1, width, height, count, colours, x, y, [0, 0], [0, 0]] =
            bytes.as_chunks::<2>().0.as_array()?
        else {
            return None;
        };
        let own = Self {
            colours: u16::from_le_bytes(colours),
            count:   u16::from_le_bytes(count),
            format:  Format::from_byte(format)?,
            height:  u16::from_le_bytes(height),
            length:  long(l0, l1),
            part:    Part::new(u16::from_le_bytes(part)),
            place:   long(p0, p1),
            sum:     long(s0, s1),
            width:   u16::from_le_bytes(width),
            x:       i16::from_le_bytes(x),
            y:       i16::from_le_bytes(y),
        };
        let end = own.place.checked_add(own.length)?;
        let is_there = own.place >= ROOM.saturating_cast() && own.place.is_multiple_of(LENGTH_U32) && end <= FLASH;
        (is_there && own.fits()).then_some(own)
    }

    /// Get the sectors that it needs.
    #[inline]
    pub fn sectors(&self) -> impl Iterator<Item = Sector> {
        // nonzero: a constant.
        let first = self.place.wrapping_div(LENGTH_U32);
        let count = self.length.div_ceil(LENGTH_U32);
        (first..first.saturating_add(count)).filter_map(|number| Sector::new(number.saturating_cast()))
    }

    /// Get the bytes.
    #[expect(clippy::as_conversions, reason = "the discriminant is the number of the format")]
    fn to_bytes(self) -> Bytes {
        let mut bytes = [0; ENTRY];
        let [p0, p1, p2, p3] = self.place.to_le_bytes();
        let [l0, l1, l2, l3] = self.length.to_le_bytes();
        let [s0, s1, s2, s3] = self.sum.to_le_bytes();
        let pairs = [
            self.part.get().to_le_bytes(),
            [self.format as u8, 0],
            [p0, p1],
            [p2, p3],
            [l0, l1],
            [l2, l3],
            [s0, s1],
            [s2, s3],
            self.width.to_le_bytes(),
            self.height.to_le_bytes(),
            self.count.to_le_bytes(),
            self.colours.to_le_bytes(),
            self.x.to_le_bytes(),
            self.y.to_le_bytes(),
        ];
        for (into, from) in bytes.iter_mut().zip(pairs.as_flattened()) {
            *into = *from;
        }
        bytes
    }
}

/// Head of an index.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Head {
    /// Bytes of the head with its entries.
    pub length:  usize,
    /// CRC-32/MPEG-2 of all but its own four bytes.
    pub sum:     u32,
    /// Version of the pictures.
    pub version: [u8; 3],
}

impl Head {
    /// Read the first bytes of an index, whose check value can still be wrong.
    /// `None` if they are not such ones.
    #[inline]
    #[must_use = "the head is only read"]
    pub fn read(bytes: &Bytes) -> Option<Self> {
        let (&sum, rest) = bytes.split_first_chunk::<4>()?;
        let &[m0, m1, m2, m3, major, minor, patch, 0, low, high, ..] = rest else { return None };
        let count = usize::from(u16::from_le_bytes([low, high]));
        let length = count.checked_add(1)?.checked_mul(ENTRY)?;
        ([m0, m1, m2, m3] == MAGIC && count <= MOST).then_some(Self {
            length,
            sum: u32::from_le_bytes(sum),
            version: [major, minor, patch],
        })
    }
}

/// Index whose check value is right.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Index<'flash> {
    /// Entries in the order of their parts.
    entries: &'flash [Bytes],
    /// Version of the pictures.
    version: [u8; 3],
}

impl<'flash> Index<'flash> {
    /// Get the entry of a `part`, `None` for one that is not there.
    #[inline]
    #[must_use = "the entry is only sought"]
    pub fn find(&self, part: Part) -> Option<Entry> { self.seek(part).map(|(_, entry)| entry) }

    /// Read the first sectors of the flash, `None` without a whole index.
    #[inline]
    #[must_use = "the index is only read"]
    pub fn read(room: &'flash [u8; ROOM], checksum: &mut dyn Checksum) -> Option<Self> {
        let (first, entries) = room.as_chunks::<ENTRY>().0.split_first()?;
        let Head { length, sum, version } = Head::read(first)?;
        let used = entries.get(..length.checked_div(ENTRY)?.checked_sub(1)?)?;
        (checksum.crc32(room.get(4..length)?) == sum).then_some(Self { entries: used, version })
    }

    /// Get the entry of a `part` with its place in the index.
    pub(crate) fn seek(&self, part: Part) -> Option<(usize, Entry)> {
        let place = self.entries.binary_search_by_key(&part, number).ok()?;
        Some((place, Entry::from_bytes(self.entries.get(place)?)?))
    }

    /// Get the version.
    #[inline]
    #[must_use = "the version is only read"]
    pub const fn version(&self) -> [u8; 3] { self.version }
}

/// Write the index of `entries`, which are in the order of their parts. Returns
/// whether it is right.
#[inline]
#[must_use = "a wrong index must not reach a display"]
pub fn write(room: &mut [u8; ROOM], version: [u8; 3], entries: &[Entry], checksum: &mut dyn Checksum) -> bool {
    let is_sorted = entries.is_sorted_by(|one, next| one.part < next.part);
    let are_valid = entries.iter().all(|own| Entry::from_bytes(&own.to_bytes()) == Some(*own));
    if entries.len() > MOST || !is_sorted || !are_valid {
        return false;
    }
    room.fill(0xFF);
    let [major, minor, patch] = version;
    let [low, high] = entries.len().saturating_cast::<u16>().to_le_bytes();
    let [m0, m1, m2, m3] = MAGIC;
    let mut head = [0; ENTRY];
    for (into, from) in head.iter_mut().skip(4).zip([m0, m1, m2, m3, major, minor, patch, 0, low, high]) {
        *into = from;
    }
    let bytes = iter::once(head).chain(entries.iter().map(|own| own.to_bytes()));
    for (into, from) in room.as_chunks_mut::<ENTRY>().0.iter_mut().zip(bytes) {
        *into = from;
    }
    let end = entries.len().saturating_add(1).saturating_mul(ENTRY);
    let sum = checksum.crc32(room.get(4..end).unwrap_or_default());
    if let Some(into) = room.first_chunk_mut() {
        *into = sum.to_le_bytes();
    }
    true
}

/// Get a number of four bytes.
const fn long([b0, b1]: [u8; 2], [b2, b3]: [u8; 2]) -> u32 { u32::from_le_bytes([b0, b1, b2, b3]) }

/// Get the part of an entry.
const fn number(bytes: &Bytes) -> Part {
    let &[low, high, ..] = bytes;
    Part::new(u16::from_le_bytes([low, high]))
}

const _: () = assert!(ROOM == LENGTH.strict_mul(SECTORS.saturating_cast()), "the index fills its sectors");

#[cfg(test)]
mod tests {
    use super::{Entry, Format, Index, ROOM, write};
    use crate::{
        part::Part,
        sector::{LENGTH_U32, Sector},
    };
    use alloc::{boxed::Box, vec, vec::Vec};
    use ecam_model::checksum::Software;

    /// Flash with zeros.
    static EMPTY: [u8; ROOM] = [0; ROOM];

    /// Get an empty room.
    fn room() -> Box<[u8; ROOM]> { Box::new(EMPTY) }

    /// Get a picture with 10 x 20 points.
    const fn picture(number: u16, place: u32) -> Entry {
        Entry {
            colours: 256,
            count: 2,
            format: Format::Colours,
            height: 20,
            length: 1_424,
            part: Part::new(number),
            place,
            sum: 7,
            width: 10,
            x: -3,
            y: 40,
        }
    }

    #[test]
    fn each_part_is_found() {
        let mut flash = room();
        let entries = [picture(3, 0x8000), picture(0x1004, 0xFF_F000)];
        assert!(write(&mut flash, [1, 2, 3], &entries, &mut Software), "a right index");
        let index = Index::read(&flash, &mut Software);
        assert_eq!(index.map(|own| own.version()), Some([1, 2, 3]), "its version");
        for entry in entries {
            assert_eq!(index.and_then(|own| own.find(entry.part)), Some(entry), "{entry:?}");
        }
        assert_eq!(index.and_then(|own| own.find(Part::new(4))), None, "a part that is not there");
    }

    #[test]
    fn a_damaged_index_is_none() {
        let mut flash = room();
        assert_eq!(Index::read(&flash, &mut Software), None, "zeros");
        flash.fill(0xFF);
        assert_eq!(Index::read(&flash, &mut Software), None, "an erased flash");
        assert!(write(&mut flash, [1, 2, 3], &[picture(3, 0x8000)], &mut Software), "a right index");
        for place in 0..64 {
            let mut damaged = flash.clone();
            damaged.iter_mut().skip(place).take(1).for_each(|byte| *byte ^= 4);
            assert_eq!(Index::read(&damaged, &mut Software), None, "byte {place}");
        }
    }

    #[test]
    fn a_wrong_entry_is_not_written() {
        let good = picture(3, 0x8000);
        for wrong in [
            vec![Entry { place: 0x7000, ..good }],
            vec![Entry { place: 0x8001, ..good }],
            vec![Entry { length: 1_423, ..good }],
            vec![Entry { colours: 0, ..good }],
            vec![Entry { format: Format::Haze, ..good }],
            vec![Entry { format: Format::Font, length: 0, ..good }],
            vec![good, good],
        ] {
            assert!(!write(&mut room(), [0; 3], &wrong, &mut Software), "{wrong:?}");
        }
        let odd = Entry { colours: 0, format: Format::Mask, height: 5, length: 60, ..good };
        assert!(write(&mut room(), [0; 3], &[odd], &mut Software), "an odd height has whole bytes");
    }

    #[test]
    fn a_part_has_whole_sectors() {
        let own = Entry { length: LENGTH_U32.strict_add(1), place: 0x9000, ..picture(3, 0) };
        assert_eq!(own.sectors().map(Sector::get).collect::<Vec<_>>(), [9, 10], "two");
    }
}
