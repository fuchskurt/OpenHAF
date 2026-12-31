//! CRC unit, which calculates the checksums of the flash and the remote
//! control.

use core::cell::RefCell;
use deskshift_model::checksum::Checksum;
use embassy_stm32::{
    Peri,
    crc::{Config, ConfigError, Crc, InputReverseConfig, PolySize},
    peripherals::CRC,
};

/// Polynomial of IEEE 802.3.
const POLYNOMIAL: u32 = 0x04C1_1DB7;

/// Unit, shared by the tasks of the thread's executor.
pub type Unit = RefCell<Crc<'static>>;

/// Handle of the unit for one task. A checksum begins and ends without a wait.
#[derive(Clone, Copy)]
pub struct Checker(pub &'static Unit);

impl Checksum for Checker {
    fn begin(&mut self) { self.0.borrow_mut().reset(); }

    fn end(&mut self) -> u32 { !self.0.borrow().read() }

    fn feed(&mut self, bytes: &[u8]) { self.0.borrow_mut().feed_bytes(bytes); }
}

/// Set the unit up.
///
/// # Errors
/// If the unit does not take the polynomial.
pub fn unit(peripheral: Peri<'static, CRC>) -> Result<Unit, ConfigError> {
    let config = Config::new(InputReverseConfig::Byte, true, PolySize::Width32, u32::MAX, POLYNOMIAL)?;
    Ok(RefCell::new(Crc::new(peripheral, config)))
}
