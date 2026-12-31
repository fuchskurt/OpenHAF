//! Supervision of the critical tasks.

use ecam_model::time::Millis;

/// Number of supervised tasks.
pub const TASKS: usize = 5;

/// Longest time in milliseconds between two rounds of a task: four rounds of
/// the slowest ones, which have 50 ms.
const LIMIT: u32 = 200;

/// Round counts of the tasks.
pub type Rounds = [u32; TASKS];

/// Liveness check, whose result feeds the watchdog.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Liveness {
    /// Time of the last change of each count.
    changed: [Millis; TASKS],
    /// Counts at the last check.
    rounds:  Rounds,
}

impl Liveness {
    /// Whether every task has run within its limit.
    #[inline]
    #[must_use = "the watchdog is fed only then"]
    pub fn check(&mut self, now: Millis, rounds: Rounds) -> bool {
        let mut is_alive = true;
        for ((changed, last), count) in self.changed.iter_mut().zip(&mut self.rounds).zip(rounds) {
            if *last != count {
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
    pub const fn new(now: Millis) -> Self { Self { changed: [now; TASKS], rounds: [0; TASKS] } }
}

#[cfg(test)]
mod tests {
    use super::{Liveness, TASKS};
    use ecam_model::time::Millis;

    #[test]
    fn tasks_that_count_keep_the_machine_running() {
        let mut liveness = Liveness::new(Millis::START);
        for round in 1..100_u32 {
            let now = Millis::new(round.strict_mul(100).into());
            assert!(liveness.check(now, [round; TASKS]), "alive in round {round}");
        }
    }

    #[test]
    fn each_task_that_stops_is_noticed() {
        for task in 0..TASKS {
            let mut liveness = Liveness::new(Millis::START);
            let counts = |round: u32| {
                let mut rounds = [round; TASKS];
                rounds.iter_mut().skip(task).take(1).for_each(|count| *count = 1);
                rounds
            };
            assert!(liveness.check(Millis::new(100), counts(1)), "all have run");
            assert!(liveness.check(Millis::new(300), counts(2)), "task {task} has its time");
            assert!(!liveness.check(Millis::new(301), counts(3)), "task {task} stands still");
        }
    }

    #[test]
    fn a_task_that_never_starts_is_noticed() {
        assert!(!Liveness::new(Millis::START).check(Millis::new(201), [0; TASKS]), "no count at all");
    }
}
