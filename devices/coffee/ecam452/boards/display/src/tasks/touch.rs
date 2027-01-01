//! Touches of the display and of its keys.
#![expect(clippy::future_not_send, reason = "a task never leaves its executor")]

use crate::{
    board::touch::{Heard, Panel, Parts},
    wires::{Wires, now},
};
use cortex_m::peripheral::SCB;
use ecam_display::exchange::User;
use ecam_screen::{keys::Keys, touch::Event};
use embassy_time::{Duration, Instant, Timer};

/// Time without a message after which a finger is lost, and the panel is asked
/// whether it still works.
const LOST: Duration = Duration::from_secs(10);

/// Time between two looks while the finger has not chosen a key.
const CHOICE: Duration = Duration::from_millis(20);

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
    let mut keys = Keys::new();
    let mut heard = Instant::now();
    loop {
        match panel.next(if keys.is_open() { CHOICE } else { LOST }).await {
            Some(Heard::Touch(event)) => {
                heard = Instant::now();
                let is_active = matches!(event, Event::Finger(_) | Event::Keys(1..));
                wires.user.set(if is_active { User::Active } else { User::Away });
                if let Event::Keys(fields) = event {
                    if let Some(key) = keys.take(now(), fields) {
                        wires.touches.send(Event::Key(key)).await;
                    }
                } else {
                    wires.touches.send(event).await;
                }
            },
            None => return,
            Some(Heard::Nothing) if heard.elapsed() < LOST => {},
            Some(Heard::Nothing) => {
                heard = Instant::now();
                keys = Keys::new();
                if wires.user.get() == User::Active {
                    lose(wires).await;
                }
                if !panel.answers().await {
                    return;
                }
            },
        }
        if let Some(key) = keys.look(now()) {
            wires.touches.send(Event::Key(key)).await;
        }
        *trouble = None;
    }
}

/// Tell that the finger is lost.
async fn lose(wires: &Wires) {
    wires.user.set(User::Away);
    wires.touches.send(Event::Lost).await;
}
