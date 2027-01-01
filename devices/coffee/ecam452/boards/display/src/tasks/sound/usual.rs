//! Tones of the firmware, all with one frequency.
#![expect(clippy::future_not_send, reason = "a task never leaves its executor")]

use crate::{board::lamps::Buzzer, wires::Wires};
use embassy_time::Timer;

/// Make the tones that the screen orders.
#[embassy_executor::task]
pub async fn run(mut buzzer: Buzzer, wires: &'static Wires) -> ! {
    loop {
        for &(hertz, millis) in wires.tone.wait().await.tone.notes() {
            if hertz > 0 {
                buzzer.start();
            }
            Timer::after_millis(millis.into()).await;
            buzzer.stop();
        }
    }
}
