//! Feeds the watchdog while the link and the screen go on, and resets the chip
//! if the power board is silent for long. In the surface it also keeps the
//! proof that the program works, and looks after the temperature of the chip.
#![expect(clippy::future_not_send, reason = "a task never leaves its executor")]

#[cfg(feature = "surface")] pub mod health;

#[cfg(feature = "surface")]
use crate::tasks::supervisor::health::Health;
use crate::wires::{Wires, now};
use core::cell::Cell;
use cortex_m::peripheral::SCB;
use embassy_stm32::{peripherals::IWDG1, wdg::IndependentWatchdog};
use embassy_time::{Duration, Ticker};

/// Interval between two checks.
const STEP: Duration = Duration::from_secs(1);

/// Time in ms without the power board after which the chip is reset, more than
/// an update of it takes. The loader then listens again, and a surface whose
/// link does not work gives way to a simpler program.
const SILENCE: u32 = 60_000;

/// Feed `watchdog`. A task that stands still leads to a reset.
#[embassy_executor::task]
pub async fn run(
    mut watchdog: IndependentWatchdog<'static, IWDG1>,
    #[cfg(feature = "surface")] mut health: Health,
    wires: &'static Wires,
) -> ! {
    let mut ticks = Ticker::every(STEP);
    let mut last = [0; 2];
    let mut linked = now();
    loop {
        ticks.next().await;
        let rounds = [&wires.rounds.link, &wires.rounds.screen].map(Cell::get);
        if rounds.iter().zip(last).all(|(&own, before)| own != before) {
            watchdog.pet();
            last = rounds;
        }
        if wires.client.borrow().is_linked(now()) {
            linked = now();
        } else if now() >= linked.after(SILENCE) {
            SCB::sys_reset();
        } else {
            // The power board can be in its update.
        }
        #[cfg(feature = "surface")]
        health.check(wires).await;
        wires.client.borrow_mut().tell(wires.vitals.get());
    }
}
