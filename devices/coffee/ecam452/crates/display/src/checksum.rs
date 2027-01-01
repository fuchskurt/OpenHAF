//! Check value of a firmware, which is read in parts.

use ecam_model::checksum::{Checksum, Software};

/// Value before the first part.
pub const START: u32 = u32::MAX;

/// Calculator that goes on with a CRC-32/MPEG-2.
pub trait Resume: Checksum {
    /// Get the value of all parts from the one before `bytes`.
    fn resume(&mut self, sum: u32, bytes: &[u8]) -> u32;
}

impl Resume for Software {
    #[inline]
    fn resume(&mut self, sum: u32, bytes: &[u8]) -> u32 {
        bytes.iter().fold(sum, |crc, &byte| {
            (0..8_u8).fold(crc ^ u32::from_be_bytes([byte, 0, 0, 0]), |rest, _| {
                let shifted = rest.wrapping_shl(1);
                if rest.leading_ones() == 0 { shifted } else { shifted ^ 0x04C1_1DB7 }
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Resume as _, START};
    use ecam_model::checksum::{Checksum as _, Software};

    #[test]
    fn parts_have_the_value_of_the_whole() {
        let parts = [&b"1"[..], b"", b"2345", b"6789"];
        let sum = parts.iter().fold(START, |before, part| Software.resume(before, part));
        assert_eq!(sum, Software.crc32(b"123456789"), "in four parts");
    }
}
