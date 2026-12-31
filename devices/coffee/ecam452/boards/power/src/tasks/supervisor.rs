//! Feeds the watchdog while all critical tasks run.

use crate::{tasks::now, wires::Watch};
use ecam_control::liveness::Liveness;
use embassy_stm32::{peripherals::IWDG, wdg::IndependentWatchdog};
use embassy_time::{Duration, Ticker};

/// Interval between two checks.
const STEP: Duration = Duration::from_millis(50);

/// Feed `watchdog`. A task that stands still leads to a reset, which turns all
/// loads off.
#[embassy_executor::task]
pub async fn run(mut watchdog: IndependentWatchdog<'static, IWDG>, watch: Watch) -> ! {
    let mut liveness = Liveness::new(now());
    let mut ticks = Ticker::every(STEP);
    loop {
        if liveness.check(now(), watch.rounds()) {
            watchdog.pet();
        }
        ticks.next().await;
    }
}
