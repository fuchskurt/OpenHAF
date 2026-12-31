//! CRC-32 of the records in the flash, the frames of the remote control and
//! the firmware.

/// Reflected polynomial of IEEE 802.3.
const POLYNOMIAL: u32 = 0xEDB8_8320;

/// Calculator of a checksum in parts.
pub trait Checksum {
    /// Begin a new checksum.
    fn begin(&mut self);

    /// Get the CRC-32 of all parts, as zlib calculates it.
    fn end(&mut self) -> u32;

    /// Add a part.
    fn feed(&mut self, bytes: &[u8]);
}

/// Calculator without a peripheral, for the host.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Software(u32);

impl Checksum for Software {
    #[inline]
    fn begin(&mut self) { self.0 = u32::MAX; }

    #[inline]
    fn end(&mut self) -> u32 { !self.0 }

    #[inline]
    fn feed(&mut self, bytes: &[u8]) {
        self.0 = bytes.iter().fold(self.0, |crc, &byte| {
            (0_u8..8).fold(crc ^ u32::from(byte), |rest, _| {
                if rest & 1 == 0 { rest.wrapping_shr(1) } else { rest.wrapping_shr(1) ^ POLYNOMIAL }
            })
        });
    }
}

/// Get the CRC-32 of `bytes`.
#[inline]
pub fn crc32<C>(checksum: &mut C, bytes: &[u8]) -> u32
where
    C: Checksum,
{
    checksum.begin();
    checksum.feed(bytes);
    checksum.end()
}

#[cfg(test)]
mod tests {
    use super::{Checksum as _, Software, crc32};

    #[test]
    fn the_check_value_of_the_catalogue_is_met() {
        assert_eq!(crc32(&mut Software::default(), b"123456789"), 0xCBF4_3926, "CRC-32/ISO-HDLC");
        assert_eq!(crc32(&mut Software::default(), &[]), 0, "nothing");
    }

    #[test]
    fn parts_make_the_same_checksum() {
        let mut checksum = Software::default();
        checksum.begin();
        for part in [&b"12345"[..], b"", b"6789"] {
            checksum.feed(part);
        }
        assert_eq!(checksum.end(), 0xCBF4_3926, "in three parts");
    }
}
