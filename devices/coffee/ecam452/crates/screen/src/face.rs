//! Faces: characters and symbols as masks that the build has drawn.

use crate::symbol::{Picture, Sign};
use core::{iter, ops::Range};

/// Bytes of an entry of a table.
const ENTRY: usize = 10;

/// Packed points of all masks behind their number of bytes.
const PACKED: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/points"));

/// Bytes of the points of all masks.
pub const POINTS: usize = match *PACKED {
    [low, high, ..] => u16::from_le_bytes([low, high]).saturating_cast(),
    _ => 0,
};

/// Code of the character that stands for an unknown one.
const UNKNOWN: u16 = 0x3F;

/// Masks of the same kind.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Face {
    /// Digits of a large amount.
    Amount,
    /// Rounded corners.
    Corners,
    /// Symbols of the tiles.
    Pictures,
    /// Symbols of the lines.
    Signs,
    /// Small text.
    Small,
    /// Text.
    Text,
}

impl Face {
    /// Get the table with the codes and places of the masks.
    const fn bytes(self) -> &'static [u8] {
        match self {
            Self::Amount => include_bytes!(concat!(env!("OUT_DIR"), "/amount")),
            Self::Corners => include_bytes!(concat!(env!("OUT_DIR"), "/corners")),
            Self::Pictures => include_bytes!(concat!(env!("OUT_DIR"), "/pictures")),
            Self::Signs => include_bytes!(concat!(env!("OUT_DIR"), "/signs")),
            Self::Small => include_bytes!(concat!(env!("OUT_DIR"), "/small")),
            Self::Text => include_bytes!(concat!(env!("OUT_DIR"), "/text")),
        }
    }

    /// Get the mask of a `character`, or that of `?`.
    pub(crate) fn character(self, character: char) -> Option<Glyph> {
        let code = u16::try_from(u32::from(character)).unwrap_or(UNKNOWN);
        self.find(code).or_else(|| self.find(UNKNOWN))
    }

    /// Get the mask with a `code`.
    pub(crate) fn find(self, code: u16) -> Option<Glyph> {
        let (table, _) = self.bytes().as_chunks::<ENTRY>();
        let place = table.binary_search_by_key(&code, |&[low, high, ..]| u16::from_le_bytes([low, high])).ok()?;
        let &[_, _, first, second, width, height, left, top, advance, _] = table.get(place)?;
        Some(Glyph { advance, face: self, height, left, offset: u16::from_le_bytes([first, second]), top, width })
    }

    /// Get the height of a line.
    pub(crate) const fn height(self) -> u16 {
        match self {
            Self::Amount => 52,
            Self::Corners => 10,
            Self::Pictures => 48,
            Self::Signs => 24,
            Self::Small => 20,
            Self::Text => 27,
        }
    }

    /// Get the width of a `text`.
    pub(crate) fn width(self, text: &str) -> u16 {
        text.chars()
            .filter_map(|own| self.character(own))
            .map(|glyph| u16::from(glyph.advance))
            .fold(0, u16::saturating_add)
    }
}

/// Mask with 4 bits of coverage for each point. Its lines are columns of the
/// display from the right to the left, each from the top down.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Glyph {
    /// Distance to the next one in a line.
    advance: u8,
    /// Face.
    face:    Face,
    /// Height in points, an even number.
    height:  u8,
    /// Distance from the left.
    left:    u8,
    /// Place of the points in the masks of the face.
    offset:  u16,
    /// Distance from the top of the line.
    top:     u8,
    /// Width in points.
    width:   u8,
}

impl Glyph {
    /// Get the distance to the next one in a line.
    pub(crate) const fn advance(self) -> u8 { self.advance }

    /// Get the distance from the left and from the top of the line.
    pub(crate) const fn place(self) -> [u8; 2] { [self.left, self.top] }

    /// Get the place of its points in those of all masks.
    #[inline]
    #[must_use = "the place is only read"]
    pub fn points(self) -> Range<usize> {
        // nonzero: a constant.
        let length = usize::from(self.width).saturating_mul(self.height.into()).wrapping_div(2);
        let first = usize::from(self.offset);
        first..first.saturating_add(length)
    }

    /// Get width and height in points of the display. The height is even.
    #[inline]
    #[must_use = "the size is only read"]
    pub const fn size(self) -> [u8; 2] { [self.width, self.height] }
}

impl Picture {
    /// Get its mask.
    #[expect(clippy::as_conversions, reason = "the discriminant is the number of the mask")]
    pub(crate) fn glyph(self) -> Option<Glyph> { Face::Pictures.find(u16::from(self as u8)) }
}

impl Sign {
    /// Get its mask.
    #[expect(clippy::as_conversions, reason = "the discriminant is the number of the mask")]
    pub(crate) fn glyph(self) -> Option<Glyph> { Face::Signs.find(u16::from(self as u8)) }
}

/// Unpack the points of all masks: two in each byte, the first one in its low
/// half.
#[inline]
pub fn unpack(into: &mut [u8]) {
    let mut packed = PACKED.iter().skip(2).flat_map(|&pair| [pair & 0x0F, pair.wrapping_shr(4)]);
    let runs = iter::from_fn(|| {
        let point = packed.next()?;
        // An empty or a full point has the length of its run less 1 behind it.
        let more = if matches!(point, 0 | 0x0F) { packed.next()? } else { 0 };
        Some(iter::repeat_n(point, usize::from(more).saturating_add(1)))
    });
    let mut points = runs.flatten();
    for pair in into {
        let (low, high) = (points.next().unwrap_or_default(), points.next().unwrap_or_default());
        *pair = low | high.wrapping_shl(4);
    }
}

#[cfg(test)]
mod tests {
    use super::{Face, POINTS, unpack};
    use crate::symbol::{Picture, Sign};
    use alloc::vec;

    #[test]
    fn each_mask_has_its_points() {
        for face in [Face::Amount, Face::Corners, Face::Pictures, Face::Signs, Face::Small, Face::Text] {
            let count = (0..=u16::MAX).filter_map(|code| face.find(code)).inspect(|glyph| {
                let expected = usize::from(glyph.width).strict_mul(glyph.height.into()).strict_div(2);
                assert_eq!(glyph.points().len(), expected, "{glyph:?}");
                assert!(glyph.points().end <= POINTS, "{glyph:?}");
                assert!(glyph.height.is_multiple_of(2), "the DMA2D wants an even height");
                assert!(u16::from(glyph.top.strict_add(glyph.height)) <= face.height().strict_add(4), "{glyph:?}");
            });
            assert!(count.count() > 3, "{face:?}");
        }
    }

    #[test]
    #[expect(clippy::as_conversions, reason = "the discriminant is the number of the mask")]
    fn each_symbol_is_drawn() {
        let pictures = (0..=Picture::Water as u16).map(|code| Face::Pictures.find(code));
        let mut points = vec![0; POINTS];
        unpack(&mut points);
        for glyph in pictures.chain((0..=Sign::Warning as u16).map(|code| Face::Signs.find(code))) {
            let has_points = glyph.is_some_and(|own| {
                points.get(own.points()).unwrap_or_default().iter().any(|&pair| pair & 0x0F == 0x0F)
            });
            assert!(has_points, "{glyph:?}");
        }
    }

    #[test]
    fn an_unknown_character_is_a_question_mark() {
        for character in ['\u{20AC}', '\u{1F600}'] {
            assert_eq!(Face::Text.character(character), Face::Text.character('?'), "{character}");
        }
        assert!(Face::Text.character('\u{DF}') != Face::Text.character('?'), "a letter with its mask");
    }
}
