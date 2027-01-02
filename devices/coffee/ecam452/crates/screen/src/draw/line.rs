//! Short text that is put together.

use core::str;
use ecam_messages::setting::Language;

/// Most bytes.
const ROOM: usize = 88;

/// Text. What finds no room is left out.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Line {
    /// Bytes of whole characters, then zeros.
    bytes:  [u8; ROOM],
    /// Number of used bytes.
    length: usize,
}

impl Line {
    /// Get the text.
    pub fn as_str(&self) -> &str {
        self.bytes.get(..self.length).and_then(|bytes| str::from_utf8(bytes).ok()).unwrap_or_default()
    }

    /// Create an empty text.
    pub const fn new() -> Self { Self { bytes: [0; ROOM], length: 0 } }

    /// Add a whole number.
    pub fn number(self, number: u32) -> Self {
        // nonzero: a constant.
        let (rest, digit) = (number.wrapping_div(10), number.wrapping_rem(10));
        let own = if rest == 0 { self } else { self.number(rest) };
        own.text(char::from_digit(digit, 10).unwrap_or_default().encode_utf8(&mut [0; 4]))
    }

    /// Add a number of tenths with the sign of the `language` between.
    pub fn tenths(self, number: u32, language: Language) -> Self {
        let sign = if language == Language::German { "," } else { "." };
        // nonzero: a constant.
        self.number(number.wrapping_div(10)).text(sign).number(number.wrapping_rem(10))
    }

    /// Add a `text`.
    pub fn text(mut self, text: &str) -> Self {
        let end = self.length.saturating_add(text.len());
        if let Some(place) = self.bytes.get_mut(self.length..end) {
            place.copy_from_slice(text.as_bytes());
            self.length = end;
        }
        self
    }

    /// Add a version.
    pub fn version(self, [major, minor, patch]: [u8; 3]) -> Self {
        self.number(major.into()).text(".").number(minor.into()).text(".").number(patch.into())
    }
}

#[cfg(test)]
mod tests {
    use super::Line;
    use ecam_messages::setting::Language;

    #[test]
    fn it_has_numbers_and_texts() {
        let line = Line::new()
            .number(0)
            .text(" ")
            .number(1_204)
            .text(" ")
            .tenths(205, Language::German)
            .text(" ")
            .version([1, 20, 3]);
        assert_eq!(line.as_str(), "0 1204 20,5 1.20.3", "all kinds");
    }

    #[test]
    fn a_text_without_room_is_left_out() {
        let line = Line::new()
            .text("0123456789".repeat(8).as_str())
            .text("012345")
            .text("\u{e4}\u{f6}")
            .text("a")
            .text("b")
            .text("c");
        assert_eq!(line.as_str().get(80..), Some("012345ab"), "the rest");
    }
}
