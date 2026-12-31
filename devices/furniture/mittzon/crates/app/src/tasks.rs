//! Tasks of a desk, to be spawned by the board crate.

pub mod guard;
pub mod keeper;
pub mod lift;
pub mod remote;
pub mod supervisor;

use deskshift_model::time::Moment;
use embassy_time::Instant;

/// Get the time since the start.
#[must_use = "the time is only read"]
pub(crate) fn now() -> Moment { Moment::new(Instant::now().as_micros()) }
