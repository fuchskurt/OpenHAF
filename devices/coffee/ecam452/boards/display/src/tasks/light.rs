//! Lights of the display and of the keys.
#![expect(clippy::future_not_send, reason = "a task never leaves its executor")]

use crate::{
    board::lamps::{Backlight, Keys},
    wires::Wires,
};
use embassy_time::{Duration, Ticker};

/// Steps of a full change, which takes 0.3 s.
const STEPS: u8 = 30;

/// Time of a step.
const STEP: Duration = Duration::from_millis(10);

/// Most percent of a step.
const MOST: u8 = 100_u8.div_ceil(STEPS);

/// Follow the light that the screen wants.
#[embassy_executor::task]
pub async fn run(mut backlight: Backlight, mut keys: Keys, wires: &'static Wires) -> ! {
    let mut percent = 0_u8;
    loop {
        let mut wanted = wires.glow.wait().await;
        keys.show(wanted.key);
        let mut ticks = Ticker::every(STEP);
        while percent != wanted.percent {
            percent = wanted.percent.clamp(percent.saturating_sub(MOST), percent.saturating_add(MOST));
            backlight.set(percent);
            ticks.next().await;
            if let Some(newer) = wires.glow.try_take() {
                wanted = newer;
                keys.show(wanted.key);
            }
        }
    }
}
