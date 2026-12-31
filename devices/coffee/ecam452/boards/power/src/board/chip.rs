//! Reset, faults and watchdog of the chip.

#![expect(unsafe_code, reason = "the runtime asks for unsafe handlers")]

use crate::board::loads;
use core::panic::PanicInfo;
use cortex_m::{interrupt, peripheral::SCB};
use cortex_m_rt::{ExceptionFrame, exception};
use embassy_stm32::pac::{self, iwdg::vals::Key, rcc::regs::Csr};

/// Turn all loads off and reset the chip.
pub fn reset() -> ! {
    interrupt::disable();
    loads::off();
    SCB::sys_reset()
}

/// Get the cause of the last reset, and clear it for the next one.
pub fn reset_cause() -> u32 {
    let status = pac::RCC.csr().read();
    pac::RCC.csr().modify(|control| control.set_rmvf(true));
    status.0
}

/// Start the watchdog with the timeout after a reset, 0.5 s.
pub fn start_watchdog() { pac::IWDG.kr().write(|key| key.set_key(Key::Start)); }

/// Whether the supply was lost before a reset with this `cause`.
pub const fn was_unplugged(cause: u32) -> bool { Csr(cause).pwrrstf() }

/// Handle a fault of the processor.
#[exception]
unsafe fn HardFault(_frame: &ExceptionFrame) -> ! {
    interrupt::disable();
    loads::off();
    reset()
}

/// Handle an interrupt without a handler.
#[exception]
unsafe fn DefaultHandler(_number: i16) -> ! { reset() }

/// Handle a panic.
#[panic_handler]
fn panic(_info: &PanicInfo<'_>) -> ! { reset() }
