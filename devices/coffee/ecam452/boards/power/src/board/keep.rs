//! Backup register of the permanent fault. It outlasts a reset, but not the
//! loss of the supply.

use crate::board::chip;
use ecam_model::fault::Fault;
use embassy_stm32::pac::{self, tamp::regs::Bkpr};

/// Register of the permanent fault.
const FAULT: usize = 0;

/// Keeper of the permanent fault, not clonable.
pub struct Keeper(());

impl Keeper {
    /// Get the permanent fault from before the reset.
    #[expect(clippy::unused_self, reason = "the keeper owns the register")]
    pub fn fault(&self) -> Option<Fault> { Fault::from_code(read(FAULT)) }

    /// Keep a permanent `fault`.
    #[expect(clippy::unused_self, reason = "the keeper owns the register")]
    pub fn keep(&self, fault: Fault) {
        if let Some(code) = fault.code() {
            write(FAULT, code);
        }
    }
}

/// Open the register, and clear it after the loss of the supply. `cause` is
/// that of the last reset. Call it once.
pub fn open(cause: u32) -> Keeper {
    pac::RCC.apbenr1().modify(|clocks| {
        clocks.set_pwren(true);
        clocks.set_rtcapben(true);
    });
    // The clock needs two cycles before the first access, which this read
    // takes.
    if pac::RCC.apbenr1().read().pwren() {
        pac::PWR.cr1().modify(|control| control.set_dbp(true));
    }
    if chip::was_unplugged(cause) {
        write(FAULT, 0);
    }
    Keeper(())
}

/// Get the word with this `index`.
fn read(index: usize) -> u32 { pac::TAMP.bkpr(index).read().bkp() }

/// Set the word with this `index`.
fn write(index: usize, word: u32) { pac::TAMP.bkpr(index).write(|place: &mut Bkpr| place.set_bkp(word)); }
