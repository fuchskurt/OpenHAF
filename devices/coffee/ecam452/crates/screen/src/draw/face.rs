//! Faces: characters and symbols as masks that the build has drawn.

use crate::draw::symbol::Sign;
use core::{iter, ops::Range};
#[cfg(feature = "surface")]
use ecam_pictures::part::{Family, Part};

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
    /// Rounded corners.
    Corners,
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
            Self::Corners => include_bytes!(concat!(env!("OUT_DIR"), "/corners")),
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
            Self::Corners => 10,
            Self::Signs => 24,
            Self::Small => 20,
            Self::Text => 27,
        }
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

impl Sign {
    /// Get its mask.
    #[expect(clippy::as_conversions, reason = "the discriminant is the number of the mask")]
    pub(crate) fn glyph(self) -> Option<Glyph> { Face::Signs.find(u16::from(self as u8)) }

    /// Get its mask in the flash.
    #[cfg(feature = "surface")]
    pub(crate) const fn part(self) -> Option<Part> {
        macro_rules! sign {
            ($name:literal) => {
                const { Part::named(Family::Sign, $name) }
            };
        }
        match self {
            Self::Bean => sign!("bean"),
            Self::BeanEmpty => sign!("bean-empty"),
            Self::Check => sign!("check"),
            Self::Erase => sign!("erase"),
            Self::Minus => sign!("minus"),
            Self::Next => sign!("next"),
            Self::Pencil => sign!("pencil"),
            Self::Plus => sign!("plus"),
            Self::Shift => sign!("shift"),
            Self::Star => sign!("star-chosen"),
            Self::StarEmpty => sign!("star"),
            Self::Warning => sign!("warning"),
        }
    }
}

/// Symbol on a disc.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Disc {
    /// Beans.
    Beans,
    /// Power board.
    Board,
    /// Care.
    Care,
    /// Descaling.
    Descale,
    /// Display.
    Display,
    /// Empty the water circuit.
    Empty,
    /// Water filter.
    Filter,
    /// Grounds container.
    Grounds,
    /// Information.
    Information,
    /// Milk container.
    Milk,
    /// Radio module.
    Module,
    /// Pictures of the display.
    Pictures,
    /// Power.
    Power,
    /// Profiles.
    Profiles,
    /// Rinse.
    Rinse,
    /// Settings.
    Settings,
    /// Water tank.
    Tank,
    /// Brew unit.
    Unit,
}

#[cfg(feature = "surface")]
impl Disc {
    /// Get its picture in the flash.
    pub(crate) const fn part(self) -> Option<Part> {
        macro_rules! symbol {
            ($name:literal) => {
                const { Part::named(Family::Symbol, $name) }
            };
        }
        match self {
            Self::Beans => symbol!("beans"),
            Self::Board => symbol!("board"),
            Self::Care => symbol!("care"),
            Self::Descale => symbol!("descale"),
            Self::Display => symbol!("display"),
            Self::Empty => symbol!("empty"),
            Self::Filter => symbol!("filter"),
            Self::Grounds => symbol!("grounds"),
            Self::Information => symbol!("information"),
            Self::Milk => symbol!("milk"),
            Self::Module => symbol!("module"),
            Self::Pictures => symbol!("pictures"),
            Self::Power => symbol!("power"),
            Self::Profiles => symbol!("profiles"),
            Self::Rinse => symbol!("rinse"),
            Self::Settings => symbol!("settings"),
            Self::Tank => symbol!("tank"),
            Self::Unit => symbol!("unit"),
        }
    }
}

/// Small symbol that only the flash has. Without it a page needs none.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Icon {
    /// Coffee bean.
    Bean,
    /// Power board.
    Board,
    /// Brightness.
    Brightness,
    /// Descaling.
    Descale,
    /// Display.
    Display,
    /// Energy.
    Energy,
    /// Water filter.
    Filter,
    /// Grounds container.
    Grounds,
    /// Language.
    Language,
    /// Milk container.
    Milk,
    /// Radio module.
    Module,
    /// Moon, for the standby.
    Moon,
    /// Somebody.
    Person,
    /// Pictures.
    Pictures,
    /// Power.
    Power,
    /// Changed recipe.
    Recipe,
    /// Tones.
    Speaker,
    /// Temperature.
    Temperature,
    /// Back to the begin.
    Undo,
    /// Brew unit.
    Unit,
    /// Water.
    Water,
}

#[cfg(feature = "surface")]
impl Icon {
    /// Get its mask in the flash.
    pub(crate) const fn part(self) -> Option<Part> {
        macro_rules! sign {
            ($name:literal) => {
                const { Part::named(Family::Sign, $name) }
            };
        }
        match self {
            Self::Bean => sign!("bean"),
            Self::Board => sign!("board"),
            Self::Brightness => sign!("brightness"),
            Self::Descale => sign!("descale"),
            Self::Display => sign!("display"),
            Self::Energy => sign!("energy"),
            Self::Filter => sign!("filter"),
            Self::Grounds => sign!("grounds"),
            Self::Language => sign!("language"),
            Self::Milk => sign!("milk"),
            Self::Module => sign!("module"),
            Self::Moon => sign!("scene"),
            Self::Person => sign!("person"),
            Self::Pictures => sign!("pictures"),
            Self::Power => sign!("power"),
            Self::Recipe => sign!("pencil"),
            Self::Speaker => sign!("speaker"),
            Self::Temperature => sign!("temperature"),
            Self::Undo => sign!("undo"),
            Self::Unit => sign!("unit"),
            Self::Water => sign!("humidity"),
        }
    }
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
    use crate::draw::symbol::Sign;
    use alloc::vec;

    #[test]
    fn each_mask_has_its_points() {
        for face in [Face::Corners, Face::Signs, Face::Small, Face::Text] {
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
        let mut points = vec![0; POINTS];
        unpack(&mut points);
        for glyph in (0..=Sign::Warning as u16).map(|code| Face::Signs.find(code)) {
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
