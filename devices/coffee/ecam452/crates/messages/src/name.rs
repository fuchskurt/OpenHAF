//! Names of the profiles and of the beans.

use core::str;

/// Longest name in bytes of UTF-8.
pub const LENGTH: usize = 16;

/// Name without control characters, at most [`LENGTH`] bytes.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Name([u8; LENGTH]);

impl Name {
    /// Get the text, empty for none.
    #[inline]
    #[must_use = "the text is only read"]
    pub fn as_str(&self) -> &str {
        let text = self.0.split(|&byte| byte == 0).next().unwrap_or_default();
        str::from_utf8(text).unwrap_or_default()
    }

    /// Read a name from its `values`, `None` if it is invalid.
    #[inline]
    #[must_use = "the name is only read"]
    pub fn from_values(values: [u32; 4]) -> Option<Self> {
        let mut name = Self::default();
        for (into, value) in name.0.as_chunks_mut().0.iter_mut().zip(values) {
            *into = value.to_le_bytes();
        }
        // Nothing may follow the first zero.
        (Self::new(name.as_str()) == Some(name)).then_some(name)
    }

    /// Create from a `text`, `None` if it is too long or has control
    /// characters.
    #[inline]
    #[must_use = "the name is only made"]
    pub fn new(text: &str) -> Option<Self> {
        if text.chars().any(char::is_control) {
            return None;
        }
        let mut bytes = [0; LENGTH];
        bytes.get_mut(..text.len())?.copy_from_slice(text.as_bytes());
        Some(Self(bytes))
    }

    /// Get the values, the first byte lowest.
    #[inline]
    #[must_use = "the values are only made"]
    pub fn values(&self) -> [u32; 4] {
        let mut values = [0; 4];
        for (into, &bytes) in values.iter_mut().zip(self.0.as_chunks().0) {
            *into = u32::from_le_bytes(bytes);
        }
        values
    }
}

#[cfg(test)]
mod tests {
    use super::Name;

    #[test]
    fn names_go_both_ways() {
        for text in ["", "J\u{fc}rgen", "0123456789abcdef", "\u{e4}\u{f6}\u{fc}\u{c4}\u{d6}\u{dc}\u{df}\u{e9}"] {
            let name = Name::new(text);
            assert_eq!(name.as_ref().map(Name::as_str), Some(text), "the text");
            assert_eq!(name.and_then(|own| Name::from_values(own.values())), name, "{text}");
        }
        assert_eq!(Name::new("Jo").map(|name| name.values()), Some([0x6F4A, 0, 0, 0]), "the first byte is lowest");
    }

    #[test]
    fn invalid_names_are_refused() {
        for text in ["0123456789abcdefg", "\u{e4}\u{f6}\u{fc}\u{c4}\u{d6}\u{dc}\u{df}\u{e9}a", "a\nb", "a\0"] {
            assert_eq!(Name::new(text), None, "{text:?}");
        }
        for values in [[0x0061_0062, 0, 0, 0], [0xFF, 0, 0, 0], [0, 1, 0, 0]] {
            assert_eq!(Name::from_values(values), None, "{values:X?}");
        }
    }
}
