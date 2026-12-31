//! CRC unit, which calculates the check values of telegrams and of the EEPROM.

use ecam_model::checksum::Checksum;
use embassy_stm32::{
    Peri,
    pac::{self, crc::vals::Polysize},
    peripherals::CRC,
    rcc,
};

/// Check value of the telegrams.
const CRC16: Kind = Kind { polynomial: 0x1021, size: Polysize::Polysize16, start: 0x1D0F };
/// Check value of the EEPROM, the CRC-32/MPEG-2.
const CRC32: Kind = Kind { polynomial: 0x04C1_1DB7, size: Polysize::Polysize32, start: u32::MAX };

/// Kind of a check value.
struct Kind {
    /// Polynomial.
    polynomial: u32,
    /// Its length.
    size:       Polysize,
    /// Start value.
    start:      u32,
}

/// Unit.
pub struct Checker(Peri<'static, CRC>);

impl Checker {
    /// Calculate the value of `bytes`, which the unit then has.
    #[expect(clippy::needless_pass_by_ref_mut, clippy::unused_self, reason = "the unit does one calculation at a time")]
    fn feed(&mut self, kind: &Kind, bytes: &[u8]) {
        let unit = pac::CRC;
        unit.init().write_value(kind.start);
        unit.pol().write_value(kind.polynomial);
        unit.cr().write(|control| control.set_polysize(kind.size));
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
    }

    /// Turn the unit on.
    pub fn new(unit: Peri<'static, CRC>) -> Self {
        rcc::enable_and_reset::<CRC>();
        Self(unit)
    }
}

impl Checksum for Checker {
    fn crc16(&mut self, bytes: &[u8]) -> u16 {
        self.feed(&CRC16, bytes);
        pac::CRC.dr16().read()
    }

    fn crc32(&mut self, bytes: &[u8]) -> u32 {
        self.feed(&CRC32, bytes);
        pac::CRC.dr32().read()
    }
}
