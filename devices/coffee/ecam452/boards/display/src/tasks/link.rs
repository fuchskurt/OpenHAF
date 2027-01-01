//! Exchange of blocks with the power board.
#![expect(clippy::future_not_send, reason = "a task never leaves its executor")]

use crate::{
    board::{checksum::Checker, link::Link},
    wires::{Wires, count, now},
};
use cortex_m::peripheral::SCB;
use ecam_display::exchange::{Message, Program, Sender};
use embassy_time::{Duration, Instant, Timer};

/// Time from one exchange to the next one.
const PERIOD: Duration = Duration::from_millis(10);

/// Least pause after an exchange.
const PAUSE: Duration = Duration::from_millis(2);

/// Pause after a damaged block, in which the power board starts anew, and after
/// a start, as a reset can have broken an exchange off.
const LONG_PAUSE: Duration = Duration::from_millis(30);

/// Exchange blocks all the time.
#[embassy_executor::task]
pub async fn run(mut link: Link, mut checker: Checker, wires: &'static Wires) -> ! {
    Timer::after(LONG_PAUSE).await;
    loop {
        let begin = Instant::now();
        let message = wires.client.borrow_mut().next(now());
        let sender = Sender { program: Program::Firmware, user: wires.user.get() };
        let block = message.to_block(sender, &mut checker);
        let answer = link.exchange(&block).await.and_then(|own| Message::read(own, &mut checker));
        let end = Instant::now();
        let next = if let Some((_, received)) = answer {
            if wires.client.borrow_mut().receive(now(), &received) {
                wires.changed.signal(());
            }
            begin.saturating_add(PERIOD).max(end.saturating_add(PAUSE))
        } else {
            end.saturating_add(LONG_PAUSE)
        };
        if wires.client.borrow().is_restarting(now()) {
            SCB::sys_reset();
        }
        count(&wires.rounds.link);
        Timer::at(next).await;
    }
}
