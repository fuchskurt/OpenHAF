//! Check values of the frames.

/// Kind of a check value.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[expect(clippy::exhaustive_enums, reason = "the protocol has no other")]
pub enum Check {
    /// Two bytes, CRC-16 with the start value 0x1D0F.
    Crc,
    /// One byte, exclusive or with the start value 0x55.
    Xor,
}

/// Get the exclusive or of `bytes` with the start value 0x55.
#[inline]
#[must_use = "the check value is only computed"]
pub fn xor(bytes: &[u8]) -> u8 { bytes.iter().fold(0x55, |sum, byte| sum ^ byte) }

#[cfg(test)]
mod tests {
    use super::xor;

    #[test]
    fn check_values_are_those_of_the_original() {
        assert_eq!(xor(&[0xA0, 5, 0xA4, 0xF0, 0xCC]), 0x68, "an answer to the module");
        assert_eq!(xor(&[]), 0x55, "the start value");
    }
}
