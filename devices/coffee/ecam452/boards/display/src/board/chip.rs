//! Faults of the chip. Each one resets it, and the loader runs again.

#![expect(unsafe_code, reason = "the runtime asks for unsafe handlers")]

use core::panic::PanicInfo;
use cortex_m::peripheral::SCB;
use cortex_m_rt::{ExceptionFrame, exception};

/// Handle a fault of the processor.
#[exception]
unsafe fn HardFault(_frame: &ExceptionFrame) -> ! { SCB::sys_reset() }

/// Handle an interrupt without a handler.
#[exception]
unsafe fn DefaultHandler(_number: i16) -> ! { SCB::sys_reset() }

/// Handle a panic.
#[panic_handler]
fn panic(_info: &PanicInfo<'_>) -> ! { SCB::sys_reset() }
