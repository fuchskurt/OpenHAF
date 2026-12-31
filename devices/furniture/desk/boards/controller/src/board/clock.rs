//! Clock of `embassy-time` with TIM17.
//!
//! The driver of `embassy-stm32` needs a timer with two channels. On this chip
//! the motors have all of them. TIM17 has one, and keeps its overflow in the
//! same register as its count.

use crate::board::clocks::MEGAHERTZ;
use core::{
    cell::{Cell, RefCell},
    task::Waker,
};
use embassy_stm32::{
    Peri,
    interrupt,
    interrupt::InterruptExt as _,
    pac::{self, timer::vals::Urs},
    peripherals::TIM17,
    rcc,
};
use embassy_sync::blocking_mutex::CriticalSectionMutex;
use embassy_time_driver::{Driver, time_driver_impl};
use embassy_time_queue_utils::Queue;

/// Divider of the clock for a count in µs, less 1.
const DIVIDER: u16 = MEGAHERTZ.strict_sub(1);

/// Bits of the counter.
const BITS: u32 = 16;

/// Time in µs before an alarm at which its comparison is armed: one period.
/// Alarms that are further away get their turn at an overflow.
const AHEAD: u64 = 0x1_0000;

/// Clock.
struct Clock {
    /// Overflows of the counter.
    periods: CriticalSectionMutex<Cell<u64>>,
    /// Waiting tasks.
    queue:   CriticalSectionMutex<RefCell<Queue>>,
}

impl Clock {
    /// Arm the comparison for the moment `at`, and get whether it is still to
    /// come.
    fn arm(&self, at: u64) -> bool {
        let now = self.now();
        let is_near = at.saturating_sub(now) < AHEAD;
        let timer = pac::TIM17;
        timer.ccr(0).write(|value| value.set_ccr(at.wrapping_cast()));
        timer.dier().modify(|sources| sources.set_ccie(0, is_near));
        // The counter may have passed the moment meanwhile.
        at > self.now()
    }

    /// Wake the tasks whose moment has come, and arm the next one.
    fn dispatch(&self) {
        self.queue.lock(|queue| {
            let mut waiting = queue.borrow_mut();
            while !self.arm(waiting.next_expiration(self.now())) {}
        });
    }

    /// Handle an overflow or a comparison.
    fn handle(&self) {
        critical_section::with(|_| {
            let timer = pac::TIM17;
            let is_over = timer.sr().read().uif();
            // Flags are cleared by a 0 and kept by a 1.
            timer.sr().write(|flags| {
                flags.0 = u32::MAX;
                flags.set_ccif(0, false);
                if is_over {
                    flags.set_uif(false);
                }
            });
            if is_over {
                self.periods.lock(|periods| periods.set(periods.get().wrapping_add(1)));
            }
            self.dispatch();
        });
    }
}

impl Driver for Clock {
    fn now(&self) -> u64 {
        self.periods.lock(|periods| {
            let count = pac::TIM17.cnt().read();
            let pending = u64::from(count.uifcpy());
            periods.get().wrapping_add(pending).wrapping_shl(BITS) | u64::from(count.cnt())
        })
    }

    fn schedule_wake(&self, at: u64, waker: &Waker) {
        critical_section::with(|_| {
            if self.queue.lock(|queue| queue.borrow_mut().schedule_wake(at, waker)) {
                self.dispatch();
            }
        });
    }
}

time_driver_impl!(static CLOCK: Clock = Clock {
    periods: CriticalSectionMutex::new(Cell::new(0)),
    queue: CriticalSectionMutex::new(RefCell::new(Queue::new())),
});

/// Interrupt of the clock.
#[interrupt]
fn TIM17() { CLOCK.handle(); }

/// Start the clock.
#[expect(unsafe_code, reason = "an interrupt is enabled")]
pub fn start(_timer: Peri<'static, TIM17>) {
    rcc::enable_and_reset::<TIM17>();
    let timer = pac::TIM17;
    timer.psc().write_value(DIVIDER);
    timer.arr().write(|end| end.set_arr(u16::MAX));
    // The divider counts from this event on, which is no overflow.
    timer.cr1().modify(|control| control.set_urs(Urs::CounterOnly));
    timer.egr().write(|event| event.set_ug(true));
    timer.cr1().modify(|control| {
        control.set_uifremap(true);
        control.set_cen(true);
    });
    timer.dier().modify(|sources| sources.set_uie(true));
    // SAFETY: the handler above is all that uses the interrupt.
    unsafe { interrupt::TIM17.enable() }
}
