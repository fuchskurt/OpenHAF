//! Check values of the pictures, a byte at a time.

use core::array;
use ecam_model::checksum::{Checksum, Software};

/// Calculator with the values of all bytes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Table([u32; 256]);

impl Table {
    /// Calculate the values.
    pub fn new() -> Self {
        // The start value is taken out again.
        Self(array::from_fn(|byte| Software.crc32(&[u8::MAX, u8::MAX, u8::MAX, !byte.saturating_cast::<u8>()])))
    }
}

impl Checksum for Table {
    fn crc32(&mut self, bytes: &[u8]) -> u32 {
        bytes.iter().fold(u32::MAX, |crc, &byte| {
            let [first, ..] = crc.to_be_bytes();
            let known = self.0.get(usize::from(first ^ byte)).copied().unwrap_or_default();
            crc.wrapping_shl(8) ^ known
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Table;
    use ecam_model::checksum::{Checksum as _, Software};

    #[test]
    fn the_table_gives_the_same_values() {
        let mut table = Table::new();
        assert_eq!(table.crc32(b"123456789"), 0x0376_E6E7, "CRC-32/MPEG-2");
        let bytes: Vec<u8> = (0..=u8::MAX).rev().collect();
        assert_eq!(table.crc32(&bytes), Software.crc32(&bytes), "all bytes");
    }
}
