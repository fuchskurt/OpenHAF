//! Short texts of Home Assistant.

use core::str;

/// Text without control characters, at most `MOST` bytes of UTF-8.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Text<const MOST: usize> {
    /// Bytes, 0 behind the end.
    bytes:  [u8; MOST],
    /// Number of bytes.
    length: u8,
}

impl<const MOST: usize> Text<MOST> {
    /// Get the text.
    #[inline]
    #[must_use = "the text is only read"]
    pub fn as_str(&self) -> &str {
        self.bytes.get(..self.length.into()).and_then(|own| str::from_utf8(own).ok()).unwrap_or_default()
    }

    /// Create from a `text`, `None` if it is too long or has control
    /// characters.
    #[inline]
    #[must_use = "the text is only made"]
    pub fn new(text: &str) -> Option<Self> {
        if text.chars().any(char::is_control) {
            return None;
        }
        let mut bytes = [0; MOST];
        bytes.get_mut(..text.len())?.copy_from_slice(text.as_bytes());
        Some(Self { bytes, length: text.len().try_into().ok()? })
    }

    /// Read a text behind its length, and get the rest of `content`.
    pub(crate) fn read(content: &[u8]) -> Option<(Self, &[u8])> {
        let (&length, rest) = content.split_first()?;
        let (own, others) = rest.split_at_checked(length.into())?;
        Some((Self::new(str::from_utf8(own).ok()?)?, others))
    }
}

impl<const MOST: usize> Default for Text<MOST> {
    #[inline]
    fn default() -> Self { Self { bytes: [0; MOST], length: 0 } }
}

#[cfg(test)]
mod tests {
    use super::Text;

    #[test]
    fn a_text_has_its_length_in_front() {
        let (text, rest) = Text::<4>::read(&[3, 0x34, 0xC2, 0xB0, 9]).unwrap_or_default();
        assert_eq!((text.as_str(), rest), ("4\u{b0}", &[9][..]), "text and rest");
        for wrong in [&[][..], &[1], &[5, 65, 65, 65, 65, 65], &[1, 0xC2], &[1, 10]] {
            assert_eq!(Text::<4>::read(wrong), None, "{wrong:X?}");
        }
    }
}
