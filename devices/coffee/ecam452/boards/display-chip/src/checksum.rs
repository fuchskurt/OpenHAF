//! CRC unit.

use ecam_display::checksum::{Resume, START};
use ecam_model::checksum::Checksum;
use embassy_stm32::pac::{CRC, RCC, crc::vals::Polysize};

/// Polynomial of the CRC-32/MPEG-2.
const CRC32: u32 = 0x04C1_1DB7;

/// Unit. Each value is calculated in one go, so several tasks can have it.
#[derive(Clone, Copy, Debug)]
pub struct Checker(());

impl Checker {
    /// Turn the unit on.
    #[inline]
    #[must_use = "the unit is only turned on"]
    pub fn new() -> Self {
        RCC.ahb1enr().modify(|clocks| clocks.set_crcen(true));
        let _enabled = RCC.ahb1enr().read();
        Self(())
    }
}

impl Default for Checker {
    #[inline]
    fn default() -> Self { Self::new() }
}

impl Checksum for Checker {
    #[inline]
    fn crc32(&mut self, bytes: &[u8]) -> u32 { self.resume(START, bytes) }
}

impl Resume for Checker {
    #[inline]
    fn resume(&mut self, sum: u32, bytes: &[u8]) -> u32 {
        CRC.init().write_value(sum);
        CRC.pol().write_value(CRC32);
        CRC.cr().write(|control| control.set_polysize(Polysize::Polysize32));
        // The reset takes the start value over.
        CRC.cr().modify(|control| control.set_reset(true));
        let (words, rest) = bytes.as_chunks();
        // The unit takes the highest byte first.
        for &word in words {
            CRC.dr32().write_value(u32::from_be_bytes(word));
        }
        for &byte in rest {
            CRC.dr8().write_value(byte);
        }
        CRC.dr32().read()
    }
}
