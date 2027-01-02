//! Touches of the display and of its keys. The task interrupts all others, so
//! that a film never delays Stop.

use crate::{
    board::touch::{Heard, Panel, Parts},
    wires::{Hand, now},
};
use core::sync::atomic::Ordering;
use cortex_m::peripheral::SCB;
use ecam_screen::input::{keys::Keys, touch::Event};
use ecam452_display_chip::mark;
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
pub async fn run(mut parts: Parts, hand: &'static Hand) -> ! {
    let mut trouble = Some(Instant::now());
    let mut was_found = false;
    loop {
        if let Some(panel) = Panel::find(&mut parts).await {
            was_found = true;
            hand.panel.signal(true);
            follow(panel, &mut trouble, hand).await;
            lose(hand).await;
        }
        if trouble.get_or_insert_with(Instant::now).elapsed() >= LIMIT {
            if was_found {
                // The power board ends a program without the display, and
                // starts none until the panel works. A simpler program does
                // not help the panel.
                mark::repeat();
                SCB::sys_reset();
            }
            hand.panel.signal(false);
        }
        Timer::after(AGAIN).await;
    }
}

/// Pass the touches on until the `panel` does not answer any more. While it
/// does, there is no `trouble`.
async fn follow(mut panel: Panel<'_>, trouble: &mut Option<Instant>, hand: &Hand) {
    let mut keys = Keys::new();
    let mut heard = Instant::now();
    loop {
        match panel.next(if keys.is_open() { CHOICE } else { LOST }).await {
            Some(Heard::Touch(event)) => {
                heard = Instant::now();
                let is_active = matches!(event, Event::Finger(_) | Event::Keys(1..));
                let was_active = hand.is_active.swap(is_active, Ordering::Relaxed);
                if let Event::Keys(fields) = event {
                    if let Some(key) = keys.take(now(), fields) {
                        hand.touches.send(Event::Key(key)).await;
                    }
                } else {
                    hand.touches.send(event).await;
                }
                if is_active && !was_active {
                    hand.is_new.store(true, Ordering::Relaxed);
                }
            },
            None => return,
            Some(Heard::Nothing) if heard.elapsed() < LOST => {},
            Some(Heard::Nothing) => {
                heard = Instant::now();
                keys = Keys::new();
                if hand.is_active.load(Ordering::Relaxed) {
                    lose(hand).await;
                }
                if !panel.answers().await {
                    return;
                }
            },
        }
        if let Some(key) = keys.look(now()) {
            hand.touches.send(Event::Key(key)).await;
        }
        *trouble = None;
    }
}

/// Tell that the finger is lost.
async fn lose(hand: &Hand) {
    hand.is_active.store(false, Ordering::Relaxed);
    hand.touches.send(Event::Lost).await;
}
