//! Touches of the display and of its keys.
#![expect(clippy::future_not_send, reason = "a task never leaves its executor")]

use crate::{
    board::touch::{Panel, Parts},
    wires::Wires,
};
use ecam_display::exchange::User;
use ecam_screen::touch::Event;
use embassy_time::{Duration, Timer, with_timeout};

/// Time without a message after which a touch has ended, as its last message is
/// lost.
const LOST: Duration = Duration::from_secs(10);

/// Pause after a message that tells nothing.
const PAUSE: Duration = Duration::from_millis(2);

/// Read the messages of the touch panel.
#[embassy_executor::task]
pub async fn run(parts: Parts, wires: &'static Wires) -> ! {
    let mut panel = Panel::start(parts).await;
    loop {
        let events = match with_timeout(LOST, panel.next()).await {
            Ok(Some(event)) => [Some(event), None],
            Ok(None) => {
                Timer::after(PAUSE).await;
                continue;
            },
            Err(_) if wires.user.get() == User::Active => [Some(Event::Gone), Some(Event::Key(None))],
            Err(_) => continue,
        };
        for event in events.into_iter().flatten() {
            wires.user.set(if matches!(event, Event::Finger(_) | Event::Key(Some(_))) {
                User::Active
            } else {
                User::Away
            });
            wires.touches.send(event).await;
        }
    }
}
