//! Mark of the last start, which outlasts a reset, see [`ecam_display::trial`].
#![expect(unsafe_code, reason = "the mark has a fixed place in the RAM")]

use core::ptr::with_exposed_provenance_mut;
use cortex_m::asm;
use ecam_display::trial::{Mark, Trial};
use embassy_stm32::pac::RCC;

/// Place of the mark, which no program, buffer or loader uses.
pub const PLACE: usize = 0x240B_FFE0;

/// Erase the mark, for a start as after a new supply.
#[inline]
pub fn erase() { set([0; 2]); }

/// Write the mark of `trial`, or erase it.
fn keep(trial: Option<Trial>) { trial.map_or_else(erase, write); }

/// Get the trial of this supply that began last.
#[inline]
#[must_use = "the trial is only read"]
pub fn read() -> Option<Trial> {
    let place = with_exposed_provenance_mut::<u32>(PLACE);
    // SAFETY: the address is in the AXI SRAM, and each content is valid.
    let mark = [0, 1].map(|number| unsafe { place.wrapping_add(number).read_volatile() });
    Trial::from_mark(mark)
}

/// Write a mark.
fn set(mark: Mark) {
    let place = with_exposed_provenance_mut::<u32>(PLACE);
    for (number, word) in (0..).zip(mark) {
        // SAFETY: the address is in the AXI SRAM, and nothing else is there.
        unsafe { place.wrapping_add(number).write_volatile(word) }
    }
    asm::dsb();
}

/// Let the next start be this one once more.
#[inline]
pub fn repeat() { keep(read().and_then(Trial::before)); }

/// Keep what counts after a loss of the supply, if this start follows one.
#[inline]
pub fn take_supply() {
    let cause = RCC.rsr().read();
    if cause.porrstf() || cause.borrstf() {
        keep(Trial::after_supply(read()));
    }
    RCC.rsr().modify(|flags| flags.set_rmvf(true));
}

/// Keep the `trial` for the next start.
#[inline]
pub fn write(trial: Trial) { set(trial.to_mark()); }
