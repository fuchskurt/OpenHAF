//! Exchange of blocks with the power board.
#![expect(clippy::future_not_send, reason = "a task never leaves its executor")]

use crate::{
    board::link::Link,
    wires::{Wires, count, now, restart},
};
use core::sync::atomic::Ordering;
use ecam_display::exchange::{Message, Program, Sender, User};
use ecam_talk::request::Request;
use ecam452_display_chip::checksum::Checker;
use embassy_time::{Duration, Instant, Timer};

/// Time from one exchange to the next one.
const PERIOD: Duration = Duration::from_millis(10);

/// The same while sectors of the pictures come.
const QUICK_PERIOD: Duration = Duration::from_millis(4);

/// Time after the last request for a sector in which the next one is expected.
const SECTORS: Duration = Duration::from_millis(200);

/// Least pause after an exchange.
const PAUSE: Duration = Duration::from_millis(2);

/// Pause after a damaged block, in which the power board starts anew, and after
/// a start, as a reset can have broken an exchange off.
const LONG_PAUSE: Duration = Duration::from_millis(30);

/// Exchange blocks all the time.
#[embassy_executor::task]
pub async fn run(mut link: Link, mut checker: Checker, wires: &'static Wires) -> ! {
    Timer::after(LONG_PAUSE).await;
    let mut quick = Instant::MIN;
    loop {
        let begin = Instant::now();
        if let Some(is_found) = wires.hand.panel.try_take() {
            wires.client.borrow_mut().take_panel(is_found);
            wires.changed.signal(());
        }
        let message = wires.client.borrow_mut().next(now());
        let user = if wires.hand.is_active.load(Ordering::Relaxed) { User::Active } else { User::Away };
        let sender = Sender { program: Program::Firmware, user };
        let block = message.to_block(sender, &mut checker);
        let answer = link.exchange(&block).await.and_then(|own| Message::read(own, &mut checker));
        let end = Instant::now();
        let next = if let Some((_, received)) = answer {
            if wires.client.borrow_mut().receive(now(), &received) {
                wires.changed.signal(());
            }
            if serve(wires).is_some() {
                quick = end.saturating_add(SECTORS);
            }
            let period = if end < quick { QUICK_PERIOD } else { PERIOD };
            begin.saturating_add(period).max(end.saturating_add(PAUSE))
        } else {
            end.saturating_add(LONG_PAUSE)
        };
        if wires.client.borrow().is_restarting(now()) || wires.client.borrow().is_renewing() {
            restart();
        }
        count(&wires.rounds.link);
        Timer::at(next).await;
    }
}

/// Answer a request for the external flash, `None` without one.
fn serve(wires: &Wires) -> Option<()> {
    let mut client = wires.client.borrow_mut();
    let message = client.take_errand()?;
    let (_, request) = Request::read(message.content())?;
    client.reply(wires.desk.borrow_mut().answer(message.tag(), &request?)?);
    wires.work.signal(());
    Some(())
}
