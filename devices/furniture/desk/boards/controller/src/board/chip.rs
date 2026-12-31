//! Reset and faults of the chip.

#![expect(unsafe_code, reason = "the runtime asks for unsafe handlers")]

use crate::board::{clocks::MEGAHERTZ, motors};
use core::panic::PanicInfo;
use cortex_m::{asm, interrupt, peripheral::SCB};
use cortex_m_rt::{ExceptionFrame, exception};
use deskshift_app::board::System;
use embassy_stm32::pac;

/// Cycles between the fall of an enable line and the release of the inputs, 2
/// ms.
const GAP: u32 = MEGAHERTZ.strict_cast::<u32>().strict_mul(2_000);

/// Shift of the flags in the status of the last reset.
const FLAGS: u32 = 24;

/// Chip, whose reset turns the enable lines of the motors into inputs.
#[derive(Debug)]
pub struct Chip;

impl System for Chip {
    fn reset() -> ! {
        interrupt::disable();
        motors::off();
        // The reset releases the inputs of the power stage.
        asm::delay(GAP);
        SCB::sys_reset()
    }
}

/// Get the flags of the last reset, and clear them for the next one.
pub fn reset_flags() -> u8 {
    let status = pac::RCC.csr().read();
    pac::RCC.csr().modify(|control| control.set_rmvf(true));
    status.0.wrapping_shr(FLAGS).saturating_cast()
}

/// Handle a fault of the processor.
#[exception]
unsafe fn HardFault(_frame: &ExceptionFrame) -> ! { Chip::reset() }

/// Handle an interrupt without a handler.
#[exception]
unsafe fn DefaultHandler(_number: i16) -> ! { Chip::reset() }

/// Handle a panic.
#[panic_handler]
fn panic(_info: &PanicInfo<'_>) -> ! { Chip::reset() }
