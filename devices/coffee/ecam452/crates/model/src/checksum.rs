//! Check values of telegrams and of the EEPROM.

/// Calculator of the check values.
pub trait Checksum {
    /// Get the CRC-16 of `bytes` with the polynomial 0x1021 and the start value
    /// 0x1D0F.
    fn crc16(&mut self, bytes: &[u8]) -> u16;

    /// Get the CRC-32/MPEG-2 of `bytes`.
    fn crc32(&mut self, bytes: &[u8]) -> u32;
}

/// Calculator without a peripheral, for the host.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Software;

impl Checksum for Software {
    #[inline]
    fn crc16(&mut self, bytes: &[u8]) -> u16 { crc16(bytes) }

    #[inline]
    fn crc32(&mut self, bytes: &[u8]) -> u32 { crc32(bytes) }
}

/// Get the CRC-16 of `bytes` with the polynomial 0x1021 and the start value
/// 0x1D0F.
fn crc16(bytes: &[u8]) -> u16 {
    bytes.iter().fold(0x1D0F, |crc: u16, &byte| {
        let mixed = crc.swap_bytes() ^ u16::from(byte);
        let low = mixed ^ (mixed & 0xFF).wrapping_shr(4);
        let high = low ^ low.wrapping_shl(12);
        high ^ (high & 0xFF).wrapping_shl(5)
    })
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
    fn the_check_values_are_those_of_the_catalogue() {
        assert_eq!(Software.crc16(b"123456789"), 0xE5CC, "CRC-16");
        assert_eq!(Software.crc32(b"123456789"), 0x0376_E6E7, "CRC-32/MPEG-2");
        assert_eq!((Software.crc16(&[]), Software.crc32(&[])), (0x1D0F, u32::MAX), "the start values");
    }

    #[test]
    fn telegrams_have_those_of_the_original() {
        assert_eq!(Software.crc16(&[0xF0, 5, 0, 0]), 0x7AAD, "an idle poll");
        assert_eq!(Software.crc16(&[0xF0, 5, 0, 1]), 0x6A8C, "a poll with an active user");
        assert_eq!(Software.crc16(&[0xF0, 6, 2, 0x6A, 1]), 0x73A1, "the command to turn on");
    }
}
