//! Tasks of the firmware.

#![expect(clippy::future_not_send, reason = "a task never leaves its executor")]

pub mod control;
pub mod converter;
pub mod counter;
pub mod guard;
pub mod office;
pub mod power;
pub mod radio;
pub mod storage;
pub mod supervisor;
pub mod switches;

use core::future::pending;
use ecam_model::time::Millis;
use embassy_time::{Instant, Timer};

/// Get the time since the start.
fn now() -> Millis { millis(Instant::now()) }

/// Convert a time of the clock.
const fn millis(instant: Instant) -> Millis { Millis::new(instant.as_millis()) }

/// Wait until `deadline`, for ever without one.
async fn until(deadline: Option<Millis>) {
    match deadline {
        Some(at) => Timer::at(Instant::from_millis(at.get())).await,
        None => pending().await,
    }
}
