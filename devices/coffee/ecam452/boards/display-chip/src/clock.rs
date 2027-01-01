//! Clock with a count for each µs.

use ecam_display::time::{self, Moment, Span};
use embassy_stm32::pac::{RCC, TIM5};

/// Counts of the HSI of 64 MHz for a µs, less 1.
const DIVIDER: u16 = 63;

/// TIM5.
#[derive(Clone, Copy, Debug)]
pub struct Clock(());

impl Clock {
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
    pub fn pause(&mut self, span: Span) { let _is_ready = self.wait(span, || false); }

    /// Wait until `is_ready`, and get whether it was so within this time.
    #[inline]
    pub fn wait<F>(&mut self, limit: Span, mut is_ready: F) -> bool
    where
        F: FnMut() -> bool,
    {
        let end = time::Clock::now(self).after(limit);
        loop {
            if is_ready() {
                return true;
            }
            if end.is_reached(time::Clock::now(self)) {
                return false;
            }
        }
    }
}

impl time::Clock for Clock {
    #[inline]
    fn now(&mut self) -> Moment { Moment::new(TIM5.cnt().read()) }
}
