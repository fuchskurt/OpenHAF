//! Kinds of texts and the fonts that they have.

use crate::draw::face::{Face, Glyph};
use core::iter;
#[cfg(feature = "surface")]
use ecam_pictures::{
    album::{Album, Picture},
    part::{Family, Part},
};

/// Bytes of an entry of a font in the flash.
#[cfg(feature = "surface")]
const ENTRY: usize = 12;

/// Kind of a text.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Type {
    /// Large amount, only digits.
    Amount,
    /// Time in the standby, only digits.
    #[cfg(feature = "surface")]
    Clock,
    /// Names without much room.
    Fine,
    /// Text of a key.
    Key,
    /// Name of the drink in the middle, and amounts of a slider.
    Name,
    /// Text beside something.
    Side,
    /// What the machine does, and what the user has to do.
    State,
    /// Name below a picture.
    Tile,
    /// Title of a page.
    Title,
    /// Large amount with its unit beside it, only digits.
    Total,
    /// Unit of a large amount.
    Unit,
}

impl Type {
    /// Get the font of the program itself.
    const fn face(self) -> Face {
        match self {
            Self::Amount | Self::Key | Self::Name | Self::Title | Self::Total => Face::Text,
            #[cfg(feature = "surface")]
            Self::Clock => Face::Text,
            Self::Fine | Self::Side | Self::State | Self::Tile | Self::Unit => Face::Small,
        }
    }

    /// Get the font in the flash.
    #[cfg(feature = "surface")]
    const fn part(self) -> Option<Part> {
        macro_rules! font {
            ($name:literal) => {
                const { Part::named(Family::Font, $name) }
            };
        }
        match self {
            Self::Amount => font!("medium-66"),
            Self::Clock => font!("light-116"),
            Self::Fine => font!("medium-15"),
            Self::Key => font!("semibold-22"),
            Self::Name => font!("semibold-30"),
            Self::Side => font!("medium-20"),
            Self::State => font!("medium-21"),
            Self::Tile => font!("medium-18"),
            Self::Title => font!("semibold-27"),
            Self::Total => font!("medium-44"),
            Self::Unit => font!("medium-26"),
        }
    }

    /// Get the next smaller one, for a text without room.
    pub const fn smaller(self) -> Option<Self> {
        match self {
            Self::Amount | Self::Fine => None,
            #[cfg(feature = "surface")]
            Self::Clock => None,
            Self::Key | Self::State => Some(Self::Side),
            Self::Name => Some(Self::Title),
            Self::Side => Some(Self::Tile),
            Self::Tile => Some(Self::Fine),
            Self::Title | Self::Unit => Some(Self::Key),
            Self::Total => Some(Self::Name),
        }
    }
}

/// Mask of a character.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mark {
    /// Of a font in the flash: distance of its points, size and place.
    #[cfg(feature = "surface")]
    Flash(u32, [u8; 2], [u8; 2]),
    /// Of the program itself.
    Own(Glyph),
}

/// Font.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Font {
    /// In the flash.
    #[cfg(feature = "surface")]
    Flash(Picture<'static>),
    /// Of the program itself.
    Own(Face),
}

impl Font {
    /// Get a character, or `?`, with the distance to the next one.
    pub fn character(self, own: char) -> Option<(Mark, u8)> {
        match self {
            #[cfg(feature = "surface")]
            Self::Flash(picture) => {
                let code = u16::try_from(u32::from(own)).unwrap_or_default();
                letter(&picture, code).or_else(|| letter(&picture, u16::from(b'?')))
            },
            Self::Own(face) => face.character(own).map(|glyph| (Mark::Own(glyph), glyph.advance())),
        }
    }

    /// Get what of `text` fits into `width`, and the ellipsis if it is not all.
    pub fn fit(self, width: u16, text: &str) -> (&str, &'static str) {
        if self.width(text) <= width {
            return (text, "");
        }
        let rest = "\u{2026}";
        let room = width.saturating_sub(self.width(rest));
        let fitting = text.char_indices().map(|(end, _)| text.get(..end).unwrap_or_default());
        (fitting.take_while(|own| self.width(own) <= room).last().unwrap_or_default(), rest)
    }

    /// Get the height of a line.
    pub const fn height(self) -> u16 {
        match self {
            #[cfg(feature = "surface")]
            Self::Flash(picture) => match picture.bytes {
                &[_, _, low, high, ..] => u16::from_le_bytes([low, high]),
                _ => 0,
            },
            Self::Own(face) => face.height(),
        }
    }

    /// Split `text` into lines that fit into `width`. A line ends at a space or
    /// behind a hyphen.
    pub fn lines(self, width: u16, text: &str) -> impl Iterator<Item = &str> {
        let (own, mut rest) = (self, text);
        iter::from_fn(move || {
            if rest.is_empty() {
                return None;
            }
            let ends = rest.match_indices([' ', '-', '\n']).map(|(place, _)| place.saturating_add(1));
            let (mut end, mut wide) = (0_usize, 0_u16);
            for next in ends.chain([rest.len()]) {
                let word = rest.get(end..next).unwrap_or_default();
                let whole = own.width(word.trim_end());
                if end > 0 && wide.saturating_add(whole) > width {
                    break;
                }
                let spaces = word.get(word.trim_end().len()..).unwrap_or_default();
                wide = wide.saturating_add(whole).saturating_add(own.width(spaces));
                end = next;
                if word.ends_with('\n') {
                    break;
                }
            }
            let (line, others) = rest.split_at_checked(end)?;
            rest = others;
            Some(line.trim_end())
        })
    }

    /// Find the font of a `kind`.
    #[cfg(feature = "surface")]
    pub fn of(kind: Type, album: Option<&Album<'static>>) -> Self {
        let found = album.zip(kind.part()).and_then(|(own, part)| own.find(part));
        found.map_or_else(|| Self::Own(kind.face()), Self::Flash)
    }

    /// Get the font of a `kind`.
    #[cfg(not(feature = "surface"))]
    pub const fn of(kind: Type) -> Self { Self::Own(kind.face()) }

    /// Get the part of a font in the flash.
    #[cfg(feature = "surface")]
    pub const fn part(self) -> Option<Part> {
        match self {
            Self::Flash(picture) => Some(picture.entry.part),
            Self::Own(_) => None,
        }
    }

    /// Get the width of a `text`.
    pub fn width(self, text: &str) -> u16 {
        text.chars()
            .filter_map(|own| self.character(own))
            .map(|(_, advance)| u16::from(advance))
            .fold(0, u16::saturating_add)
    }
}

/// Find the character with a `code` in a font of the flash.
#[cfg(feature = "surface")]
fn letter(font: &Picture<'static>, code: u16) -> Option<(Mark, u8)> {
    let (&[low, high, _, _], rest) = font.bytes.split_first_chunk::<4>()?;
    let (entries, _) = rest.as_chunks::<ENTRY>();
    let count = u16::from_le_bytes([low, high]);
    let table = entries.get(..count.into())?;
    let of = |&[first, second, ..]: &[u8; ENTRY]| u16::from_le_bytes([first, second]);
    // The first ones follow each other without a gap.
    let near = usize::from(code.checked_sub(table.first().map(of)?)?);
    let entry = match table.get(near).filter(|&own| of(own) == code) {
        Some(own) => own,
        None => table.get(table.binary_search_by_key(&code, of).ok()?)?,
    };
    let &[_, _, width, height, left, top, advance, _, o0, o1, o2, o3] = entry;
    let begin = u32::from(count).checked_mul(ENTRY.saturating_cast())?.checked_add(4)?;
    let offset = begin.checked_add(u32::from_le_bytes([o0, o1, o2, o3]))?;
    Some((Mark::Flash(offset, [width, height], [left, top]), advance))
}

#[cfg(test)]
mod tests {
    use super::Font;
    use crate::draw::face::Face;
    use alloc::vec::Vec;

    #[test]
    fn a_text_is_split_at_spaces_and_hyphens() {
        for (text, expected) in [
            ("Eis-Latte Macchiato", &["Eis-Latte", "Macchiato"][..]),
            ("Kaffee", &["Kaffee"]),
            ("", &[]),
            ("Donaudampfschifffahrt auf", &["Donaudampfschifffahrt", "auf"]),
            ("a\nb", &["a", "b"]),
        ] {
            let found: Vec<&str> = Font::Own(Face::Small).lines(130, text).collect();
            assert_eq!(found, expected, "{text}");
        }
    }

    #[test]
    fn a_long_text_gets_an_ellipsis() {
        let font = Font::Own(Face::Small);
        assert_eq!(font.fit(200, "kurz"), ("kurz", ""), "it fits");
        let (own, rest) = font.fit(60, "lang genug");
        assert!("lang genug".starts_with(own) && !own.is_empty() && rest == "\u{2026}", "{own}");
    }
}
