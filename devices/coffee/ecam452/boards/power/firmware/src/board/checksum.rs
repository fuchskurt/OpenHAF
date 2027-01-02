//! CRC unit, which calculates the check values of messages and of the EEPROM.

use ecam_model::checksum::Checksum;
use embassy_stm32::{
    Peri,
    pac::{self, crc::vals::Polysize},
    peripherals::CRC,
    rcc,
};

/// Polynomial of the CRC-32/MPEG-2.
const POLYNOMIAL: u32 = 0x04C1_1DB7;

/// Unit.
pub struct Checker(Peri<'static, CRC>);

impl Checker {
    /// Turn the unit on.
    pub fn new(unit: Peri<'static, CRC>) -> Self {
        rcc::enable_and_reset::<CRC>();
        Self(unit)
    }
}

impl Checksum for Checker {
    fn crc32(&mut self, bytes: &[u8]) -> u32 {
        let unit = pac::CRC;
        unit.init().write_value(u32::MAX);
        unit.pol().write_value(POLYNOMIAL);
        unit.cr().write(|control| control.set_polysize(Polysize::Polysize32));
        // The reset takes the start value over.
        unit.cr().modify(|control| control.set_reset(true));
        let (words, rest) = bytes.as_chunks();
        // The unit takes the highest byte first.
        for &word in words {
            unit.dr32().write_value(u32::from_be_bytes(word));
        }
        for &byte in rest {
            unit.dr8().write_value(byte);
        }
        unit.dr32().read()
    }
}
