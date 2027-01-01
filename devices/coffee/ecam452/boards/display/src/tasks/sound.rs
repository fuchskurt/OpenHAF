//! Tones.
#![expect(clippy::future_not_send, reason = "a task never leaves its executor")]

use crate::{board::lamps::Buzzer, wires::Wires};
use ecam_screen::screen::Tone;
use embassy_time::Timer;

/// Make the tones that the screen orders.
#[embassy_executor::task]
pub async fn run(mut buzzer: Buzzer, wires: &'static Wires) -> ! {
    loop {
        let (count, millis) = match wires.tone.wait().await {
            Tone::Attention => (3_u8, 120),
            Tone::Click => (1, 15),
            Tone::Done => (2, 200),
        };
        for _ in 0..count {
            buzzer.start();
            Timer::after_millis(millis).await;
            buzzer.stop();
            Timer::after_millis(millis).await;
        }
    }
}
