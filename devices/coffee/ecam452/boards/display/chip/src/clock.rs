//! Clock with a count for each µs.

use core::time::Duration;
use ecam_model::time::Millis;
use embassy_stm32::pac::{RCC, TIM5};

/// Counts of the HSI of 64 MHz for a µs, less 1.
const DIVIDER: u16 = 63;

/// Counts of the timer for a ms.
const MILLISECOND: u32 = 1_000;

/// Milliseconds since the start.
#[derive(Debug)]
pub struct Clock {
    /// Count of the timer at this time.
    count: u32,
    /// Time.
    time:  Millis,
}

impl Clock {
    /// Start with 0.
    pub(crate) fn new(_timer: Timer) -> Self { Self { count: TIM5.cnt().read(), time: Millis::START } }

    /// Get the time. It has to be called at least each hour.
    #[inline]
    pub fn now(&mut self) -> Millis {
        // nonzero: a constant.
        let passed = TIM5.cnt().read().wrapping_sub(self.count).checked_div(MILLISECOND).unwrap_or_default();
        self.count = self.count.wrapping_add(passed.saturating_mul(MILLISECOND));
        self.time = self.time.after(passed);
        self.time
    }
}

/// Timer for short waits, TIM5.
#[derive(Clone, Copy, Debug)]
pub struct Timer(());

impl Timer {
    /// Start the timer.
    pub(crate) fn new() -> Self {
        RCC.apb1lenr().modify(|clocks| clocks.set_tim5en(true));
        let _enabled = RCC.apb1lenr().read();
        TIM5.psc().write_value(DIVIDER);
        TIM5.arr().write_value(u32::MAX);
        // The divider counts from an update on.
        TIM5.egr().write(|event| event.set_ug(true));
        TIM5.cr1().modify(|control| control.set_cen(true));
        Self(())
    }

    /// Wait this long.
    #[inline]
    pub fn pause(self, time: Duration) { let _is_ready = self.wait(time, || false); }

    /// Wait until `is_ready`, and get whether it was so within this time.
    #[inline]
    pub fn wait<F>(self, limit: Duration, mut is_ready: F) -> bool
    where
        F: FnMut() -> bool,
    {
        let start = TIM5.cnt().read();
        loop {
            if is_ready() {
                return true;
            }
            if u128::from(TIM5.cnt().read().wrapping_sub(start)) > limit.as_micros() {
                return false;
            }
        }
    }
}
