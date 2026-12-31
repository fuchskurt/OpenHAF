//! Completion conditions for a step.

use super::{Orders, Running};
use crate::phase::{Phase, Until};
use ecam_model::report::Report;

/// Whether the end of `phase` is reached.
pub(super) fn is_over(running: &Running, phase: &Phase, age: u32, report: &Report) -> bool {
    let Orders { brew, grinder, pump } = running.orders;
    let shown = running.context.boiler;
    let is_poured = pump.is_none_or(|order| report.pump.is_done(order.job));
    let is_moved = brew.is_none_or(|order| report.brew.is_done(order.job));
    let is_late = phase.limit.is_some_and(|limit| age >= limit);
    is_late
        || match phase.until {
            Until::Above(least, time) => age >= time && shown.is_some_and(|reading| reading >= least),
            Until::Below(goal) => is_poured || shown.is_some_and(|reading| reading <= goal),
            Until::Ground => grinder.is_none_or(|order| report.grinder.is_done(order.job)),
            Until::Moved => is_moved && is_poured,
            Until::Pumped => is_poured,
            Until::PumpedAfter(time) => is_poured && age >= time,
            // The change has to leave the queue first.
            Until::Stored(least) => age > 0 && age >= least && running.context.is_stored,
            Until::Time | Until::User => false,
            Until::Warm(time) => age >= time && age > 0 && report.is_ready,
        }
}
