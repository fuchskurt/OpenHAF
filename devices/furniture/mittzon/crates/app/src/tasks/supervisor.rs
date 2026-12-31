//! Feeds the watchdog while all critical tasks run.

use super::now;
use crate::{
    board::{System, Watchdog},
    channels::liveness::Watch,
};
use deskshift_control::liveness::Liveness;
use embassy_time::{Duration, Ticker};

/// Interval between two checks.
const STEP: Duration = Duration::from_millis(50);

/// Channels of the supervisor task.
#[derive(Debug)]
pub struct Ports {
    /// Round counters of the other tasks.
    pub rounds: Watch<'static>,
}

/// Feed `watchdog` as long as the other tasks run.
#[inline]
pub async fn run<S, W>(mut watchdog: W, ports: Ports) -> !
where
    S: System,
    W: Watchdog,
{
    let mut liveness = Liveness::new(now());
    watchdog.feed();
    watchdog.start();
    let mut ticks = Ticker::every(STEP);
    loop {
        if !liveness.check(now(), ports.rounds.rounds()) {
            S::reset();
        }
        watchdog.feed();
        ticks.next().await;
    }
}
