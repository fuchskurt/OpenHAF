//! Touches of the display and of its keys.
#![expect(clippy::future_not_send, reason = "a task never leaves its executor")]

use crate::{
    board::touch::{Panel, Parts},
    wires::Wires,
};
use cortex_m::peripheral::SCB;
use ecam_display::exchange::User;
use ecam_screen::touch::Event;
use embassy_time::{Duration, Instant, Timer, with_timeout};

/// Time without a message after which a finger is lost, and the panel is asked
/// whether it still works.
const LOST: Duration = Duration::from_secs(10);

/// Pause before the panel is sought again.
const AGAIN: Duration = Duration::from_millis(100);

/// Time in which a panel has to answer again.
const LIMIT: Duration = Duration::from_secs(3);

/// Seek the touch panel, and read its messages.
#[embassy_executor::task]
pub async fn run(mut parts: Parts, wires: &'static Wires) -> ! {
    let mut trouble = Some(Instant::now());
    let mut was_found = false;
    loop {
        if let Some(panel) = Panel::find(&mut parts).await {
            was_found = true;
            wires.client.borrow_mut().find_panel();
            follow(panel, &mut trouble, wires).await;
            lose(wires).await;
        }
        if trouble.get_or_insert_with(Instant::now).elapsed() >= LIMIT {
            if was_found {
                // The power board ends a program without the display, and
                // starts none until the panel works.
                SCB::sys_reset();
            }
            wires.client.borrow_mut().miss_panel();
            wires.changed.signal(());
        }
        Timer::after(AGAIN).await;
    }
}

/// Pass the touches on until the `panel` does not answer any more. While it
/// does, there is no `trouble`.
async fn follow(mut panel: Panel<'_>, trouble: &mut Option<Instant>, wires: &Wires) {
    loop {
        match with_timeout(LOST, panel.next()).await {
            Ok(Some(event)) => {
                wires.user.set(if matches!(event, Event::Finger(_) | Event::Key(Some(_))) {
                    User::Active
                } else {
                    User::Away
                });
                wires.touches.send(event).await;
            },
            Ok(None) => return,
            Err(_) => {
                if wires.user.get() == User::Active {
                    lose(wires).await;
                }
                if !panel.answers().await {
                    return;
                }
            },
        }
        *trouble = None;
    }
}

/// Tell that the finger is lost, and the key, too.
async fn lose(wires: &Wires) {
    wires.user.set(User::Away);
    for event in [Event::Lost, Event::Key(None)] {
        wires.touches.send(event).await;
    }
}
