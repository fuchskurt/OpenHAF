//! Round counters of the critical tasks.

use core::sync::atomic::{AtomicU32, Ordering};
use deskshift_control::liveness::{RESTING, Rounds, TASKS};

/// Round counters.
#[derive(Debug)]
pub struct Counts([AtomicU32; TASKS]);

impl Counts {
    /// Split into the handles of the tasks and the supervisor.
    #[expect(clippy::needless_pass_by_ref_mut, reason = "each sign is given once")]
    #[must_use = "without its ends nobody can use the counts"]
    pub(crate) const fn ends(&mut self) -> (Signs<'_>, Watch<'_>) {
        let [lift, guard] = self.0.each_ref();
        (Signs { guard: Sign(guard), lift: Sign(lift) }, Watch(&self.0))
    }

    /// Create counters at 0.
    #[must_use = "the counts are only made"]
    pub(crate) const fn new() -> Self { Self([const { AtomicU32::new(0) }; TASKS]) }
}

/// Handles of the supervised tasks.
#[derive(Debug)]
pub struct Signs<'counts> {
    /// Guard.
    pub guard: Sign<'counts>,
    /// Lift.
    pub lift:  Sign<'counts>,
}

/// Liveness handle of one task.
#[derive(Debug)]
pub struct Sign<'counts>(&'counts AtomicU32);

impl Sign<'_> {
    /// Count a round of the task, the only writer of its counter.
    pub(crate) fn count(&self) {
        let next = self.0.load(Ordering::Relaxed).wrapping_add(1);
        self.0.store(if next == RESTING { 0 } else { next }, Ordering::Relaxed);
    }

    /// Tell that the task waits for an event at rest.
    pub(crate) fn rest(&self) { self.0.store(RESTING, Ordering::Relaxed); }
}

/// Supervisor handle.
#[derive(Debug)]
pub struct Watch<'counts>(&'counts [AtomicU32; TASKS]);

impl Watch<'_> {
    /// Get the current counts.
    #[must_use = "the counts are only read"]
    pub(crate) fn rounds(&self) -> Rounds { self.0.each_ref().map(|count| count.load(Ordering::Relaxed)) }
}

#[cfg(test)]
mod tests {
    use super::{Counts, RESTING};

    #[test]
    fn each_sign_counts_for_its_task() {
        let mut counts = Counts::new();
        let (signs, watch) = counts.ends();
        signs.lift.count();
        signs.guard.count();
        signs.guard.count();
        assert_eq!(watch.rounds(), [1, 2], "none is mixed up");
        signs.lift.rest();
        assert_eq!(watch.rounds(), [RESTING, 2], "one rests");
        signs.lift.count();
        assert_eq!(watch.rounds(), [0, 2], "and goes on");
    }
}
