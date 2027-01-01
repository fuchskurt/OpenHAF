//! Feeds the watchdog while the link and the screen go on. In the surface it
//! also keeps the proof that the program works, and looks after the
//! temperature of the chip.
#![expect(clippy::future_not_send, reason = "a task never leaves its executor")]

#[cfg(feature = "surface")] pub mod health;

#[cfg(feature = "surface")]
use crate::tasks::supervisor::health::Health;
use crate::wires::Wires;
use core::cell::Cell;
use embassy_stm32::{peripherals::IWDG1, wdg::IndependentWatchdog};
use embassy_time::{Duration, Ticker};

/// Interval between two checks.
const STEP: Duration = Duration::from_secs(1);

/// Feed `watchdog`. A task that stands still leads to a reset.
#[embassy_executor::task]
pub async fn run(
    mut watchdog: IndependentWatchdog<'static, IWDG1>,
    #[cfg(feature = "surface")] mut health: Health,
    wires: &'static Wires,
) -> ! {
    let mut ticks = Ticker::every(STEP);
    let mut last = [0; 2];
    loop {
        ticks.next().await;
        let rounds = [&wires.rounds.link, &wires.rounds.screen].map(Cell::get);
        if rounds.iter().zip(last).all(|(&own, before)| own != before) {
            watchdog.pet();
            last = rounds;
        }
        #[cfg(feature = "surface")]
        health.check(wires).await;
        wires.client.borrow_mut().tell(wires.vitals.get());
    }
}
