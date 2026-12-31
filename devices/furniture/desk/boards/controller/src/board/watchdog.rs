//! Independent watchdog.

use deskshift_app::board::Watchdog;
use embassy_stm32::{peripherals::IWDG, wdg::IndependentWatchdog};

/// Timeout in µs.
pub const TIMEOUT: u32 = 250_000;

/// Watchdog that nothing stops once it runs.
pub struct Feeder(pub IndependentWatchdog<'static, IWDG>);

impl Watchdog for Feeder {
    fn feed(&mut self) { self.0.pet(); }

    fn start(&mut self) { self.0.unleash(); }
}
