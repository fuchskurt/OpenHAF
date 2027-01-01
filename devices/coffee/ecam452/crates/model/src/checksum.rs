//! Check values of messages and of the EEPROM.

/// Calculator of the check values.
pub trait Checksum {
    /// Get the CRC-32/MPEG-2 of `bytes`.
    fn crc32(&mut self, bytes: &[u8]) -> u32;
}

/// Calculator without a peripheral, for the host.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Software;

impl Checksum for Software {
    #[inline]
    fn crc32(&mut self, bytes: &[u8]) -> u32 { crc32(bytes) }
}

/// Get the CRC-32/MPEG-2 of `bytes`.
fn crc32(bytes: &[u8]) -> u32 {
    bytes.iter().fold(u32::MAX, |crc, &byte| {
        (0..8_u8).fold(crc ^ u32::from_be_bytes([byte, 0, 0, 0]), |rest, _| {
            let shifted = rest.wrapping_shl(1);
            if rest.leading_ones() == 0 { shifted } else { shifted ^ 0x04C1_1DB7 }
        })
    })
}

#[cfg(test)]
mod tests {
    use super::{Checksum as _, Software};

    #[test]
    fn the_check_value_is_that_of_the_catalogue() {
        assert_eq!(Software.crc32(b"123456789"), 0x0376_E6E7, "CRC-32/MPEG-2");
        assert_eq!(Software.crc32(&[]), u32::MAX, "the start value");
    }
}
