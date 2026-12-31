//! Supervision of the critical tasks.

use deskshift_model::time::{Moment, Span};

/// Number of supervised tasks.
pub const TASKS: usize = 2;

/// Longest time between two rounds of a task. An erase of a flash page stops
/// the core for up to 40 ms.
const LIMIT: Span = Span::from_millis(100);

/// Count of a task that waits for an event at rest, and has no limit then.
pub const RESTING: u32 = u32::MAX;

/// Round counts of lift and guard.
pub type Rounds = [u32; TASKS];

/// Liveness check, whose result feeds the watchdog.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Liveness {
    /// Time of the last change of each count.
    changed: [Moment; TASKS],
    /// Counts at the last check.
    rounds:  Rounds,
}

impl Liveness {
    /// Whether every task has run within its limit.
    #[inline]
    #[must_use = "the watchdog is fed only then"]
    pub fn check(&mut self, now: Moment, rounds: Rounds) -> bool {
        let mut is_alive = true;
        for ((changed, last), count) in self.changed.iter_mut().zip(&mut self.rounds).zip(rounds) {
            if *last != count || count == RESTING {
                *last = count;
                *changed = now;
            }
            is_alive &= now.since(*changed) <= LIMIT;
        }
        is_alive
    }

    /// Create a check that starts at `now`.
    #[inline]
    #[must_use = "the supervision is only made"]
    pub const fn new(now: Moment) -> Self { Self { changed: [now; TASKS], rounds: [0; TASKS] } }
}

#[cfg(test)]
mod tests {
    use super::{Liveness, RESTING, TASKS};
    use deskshift_model::time::{Moment, Span};

    /// Get the moment after `millis`.
    fn at(millis: u32) -> Moment { Moment::START.after(Span::from_millis(millis)) }

    #[test]
    fn tasks_that_count_keep_the_desk_running() {
        let mut liveness = Liveness::new(Moment::START);
        for round in 1..100_u32 {
            assert!(liveness.check(at(round.strict_mul(50)), [round; TASKS]), "alive in round {round}");
        }
    }

    #[test]
    fn each_task_that_stops_is_noticed() {
        for task in 0..TASKS {
            let mut liveness = Liveness::new(Moment::START);
            let counts = |round: u32| {
                let mut rounds = [round; TASKS];
                rounds.iter_mut().skip(task).take(1).for_each(|count| *count = 1);
                rounds
            };
            assert!(liveness.check(at(20), counts(1)), "all have run");
            assert!(liveness.check(at(120), counts(2)), "task {task} has its time");
            assert!(!liveness.check(at(121), counts(3)), "task {task} stands still");
        }
    }

    #[test]
    fn a_resting_task_has_time() {
        let mut liveness = Liveness::new(Moment::START);
        assert!(liveness.check(at(20), [7, RESTING]), "one rests");
        assert!(liveness.check(at(60), [8, RESTING]), "for as long as it wants");
        assert!(!liveness.check(at(161), [8, RESTING]), "the other one does not");
    }

    #[test]
    fn a_task_that_never_starts_is_noticed() {
        assert!(!Liveness::new(Moment::START).check(at(101), [0; TASKS]), "no count at all");
    }
}
