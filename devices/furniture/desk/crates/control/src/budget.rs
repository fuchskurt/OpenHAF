//! Time that the motors may work, which keeps them from getting too hot.

use deskshift_model::time::{Moment, Span};

/// Number of parts of the window.
const PARTS: usize = 20;

/// Length of a part.
const PART: Span = Span::from_secs(60);

/// Number of [`Recent`] times.
const SHARES: usize = 4;

/// Parts of the window for each of them.
const SHARE: usize = PARTS.strict_div(SHARES);

/// Seconds of the motors in each 5 minutes of the window for the flash, the
/// newest first.
pub type Recent = [u8; SHARES];

/// Limits of the time of the motors in a window of 20 minutes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Limits {
    /// Time after which the desk lifts slowly.
    pub slow: Span,
    /// Time after which the desk does not lift.
    pub stop: Span,
}

/// What the motors may do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Allowance {
    /// Lift at full speed.
    Full,
    /// Lift slowly.
    Slow,
    /// Not lift.
    Spent,
}

/// Time of the motors in the last 20 minutes.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Budget {
    /// Time of the last update.
    last:  Moment,
    /// Times by part, the newest first.
    parts: [Span; PARTS],
    /// Start of the newest part.
    since: Moment,
}

impl Budget {
    /// Get what the motors may do.
    #[inline]
    #[must_use = "the motors follow it"]
    pub fn allowance(&self, limits: &Limits) -> Allowance {
        let used = self.used();
        if used >= limits.stop {
            Allowance::Spent
        } else if used >= limits.slow {
            Allowance::Slow
        } else {
            Allowance::Full
        }
    }

    /// Create a budget after a restart. It does not know how long the desk was
    /// without a supply.
    #[inline]
    #[must_use = "the budget is only made"]
    pub fn new(now: Moment, recent: Recent) -> Self {
        let mut parts = [Span::ZERO; PARTS];
        for (share, seconds) in parts.as_chunks_mut::<SHARE>().0.iter_mut().zip(recent) {
            // They were somewhere in it.
            let [_, _, ref mut middle, ..] = *share;
            *middle = Span::from_micros(u32::from(seconds).saturating_mul(1_000_000));
        }
        Self { last: now, parts, since: now }
    }

    /// Get the times for the flash. A part of a second counts as a whole one.
    #[inline]
    #[must_use = "the flash has to hold them"]
    pub fn recent(&self) -> Recent {
        let mut recent = Recent::default();
        for (seconds, share) in recent.iter_mut().zip(self.parts.as_chunks::<SHARE>().0) {
            let sum = share.iter().fold(Span::ZERO, |sum, &part| sum.saturating_add(part));
            *seconds = sum.micros().div_ceil(1_000_000).saturating_cast();
        }
        recent
    }

    /// Add the time since the last update, in which the motors were on or off.
    #[inline]
    pub fn update(&mut self, now: Moment, is_on: bool) {
        let elapsed = now.since(self.last);
        self.last = now;
        if is_on {
            let [ref mut newest, ..] = self.parts;
            *newest = newest.saturating_add(elapsed);
        }
        for _ in 0..PARTS {
            if now.since(self.since) < PART {
                return;
            }
            self.since = self.since.after(PART);
            self.parts.rotate_right(1);
            let [ref mut newest, ..] = self.parts;
            *newest = Span::ZERO;
        }
        // Longer ago than the window.
        self.since = now;
    }

    /// Get the time in the window.
    #[inline]
    #[must_use = "the time is only read"]
    pub fn used(&self) -> Span { self.parts.iter().fold(Span::ZERO, |sum, &part| sum.saturating_add(part)) }

    /// Get the time without the motors until the desk may lift again.
    #[inline]
    #[must_use = "the time is only read"]
    pub fn wait(&self, now: Moment, limits: &Limits) -> Span {
        let mut used = self.used();
        let mut wait = Span::from_micros(PART.micros().saturating_sub(now.since(self.since).micros()));
        // The oldest part leaves the window first.
        for &part in self.parts.iter().rev() {
            if used < limits.stop {
                return Span::ZERO;
            }
            used = Span::from_micros(used.micros().saturating_sub(part.micros()));
            if used < limits.stop {
                return wait;
            }
            wait = wait.saturating_add(PART);
        }
        wait
    }
}

#[cfg(test)]
mod tests {
    use super::{Allowance, Budget, Limits};
    use deskshift_model::time::{Moment, Span};

    /// Limits of the original firmware.
    const LIMITS: Limits = Limits { slow: Span::from_secs(150), stop: Span::from_secs(240) };

    /// Run for `seconds`, and get the time at the end.
    fn run(budget: &mut Budget, from: Moment, seconds: u32, is_on: bool) -> Moment {
        let mut now = from;
        for _ in 0..seconds {
            now = now.after(Span::from_secs(1));
            budget.update(now, is_on);
        }
        now
    }

    #[test]
    fn the_time_runs_out_and_comes_back() {
        let mut budget = Budget::default();
        let mut now = run(&mut budget, Moment::START, 149, true);
        assert_eq!(budget.allowance(&LIMITS), Allowance::Full, "149 s");
        now = run(&mut budget, now, 1, true);
        assert_eq!(budget.allowance(&LIMITS), Allowance::Slow, "150 s");
        now = run(&mut budget, now, 90, true);
        assert_eq!(budget.allowance(&LIMITS), Allowance::Spent, "240 s");
        now = run(&mut budget, now, 900, false);
        assert_eq!(budget.allowance(&LIMITS), Allowance::Spent, "within the window");
        now = run(&mut budget, now, 60, false);
        assert_eq!(budget.allowance(&LIMITS), Allowance::Slow, "the first minute is over");
        run(&mut budget, now, 300, false);
        assert_eq!(budget.used(), Span::ZERO, "all are");
    }

    #[test]
    fn the_time_outlasts_a_restart_and_still_runs_out() {
        let mut budget = Budget::default();
        let mut now = run(&mut budget, Moment::START, 40, true);
        now = run(&mut budget, now, 360, false);
        now = run(&mut budget, now, 200, true);
        assert_eq!((budget.recent(), budget.allowance(&LIMITS)), ([200, 0, 40, 0], Allowance::Spent), "used");
        for restart in 0_u8..5 {
            // Each time at another moment of the clock.
            let recent = budget.recent();
            budget = Budget::new(Moment::new(7), recent);
            assert_eq!(budget.recent(), recent, "restart {restart}");
            now = run(&mut budget, Moment::new(7), 320, false);
        }
        assert_eq!((budget.used(), budget.recent()), (Span::ZERO, [0; 4]), "{now:?}: also with restarts");
    }

    #[test]
    fn the_desk_knows_how_long_it_has_to_rest() {
        for (first, pause) in [(230, 0), (170, 200), (140, 500)] {
            let mut budget = Budget::default();
            let mut now = run(&mut budget, Moment::START, first, true);
            assert_eq!(budget.wait(now, &LIMITS), Span::ZERO, "{first} s: it may lift");
            now = run(&mut budget, now, pause, false);
            now = run(&mut budget, now, 60, true);
            now = run(&mut budget, now, 40, true);
            for restart in [false, true] {
                if restart {
                    budget = Budget::new(now, budget.recent());
                }
                let wait = budget.wait(now, &LIMITS).micros().strict_div(1_000_000);
                let mut later = budget.clone();
                let almost = run(&mut later, now, wait.strict_sub(1), false);
                assert_eq!(later.allowance(&LIMITS), Allowance::Spent, "{first} {pause} {restart}: {wait} s");
                run(&mut later, almost, 2, false);
                assert_ne!(later.allowance(&LIMITS), Allowance::Spent, "{first} {pause} {restart}: {wait} s");
            }
        }
    }

    #[test]
    fn a_long_sleep_clears_the_window() {
        let mut budget = Budget::default();
        run(&mut budget, Moment::START, 200, true);
        budget.update(Moment::new(4_000_000_000), false);
        assert_eq!(budget.used(), Span::ZERO, "an hour later");
    }
}
