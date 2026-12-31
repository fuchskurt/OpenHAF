//! Water left in the tank, from its two levels and the flow meter.

use crate::rhythm::Rhythm;
use ecam_model::{observation::Inputs, report, settings::Contents, time::Millis, units::Millilitres};

/// Water below the low level that the learned content includes.
const RESERVE: Millilitres = Millilitres::new(160);
/// Time in milliseconds after which a missing tank counts as empty.
const MISSING: u32 = 5_000;
/// Time in milliseconds after a job in which its pulses still count.
const LATE: u32 = 3_000;

/// Count of the flow meter at the start of a run and the water before it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Used {
    /// Water of the runs before.
    before: Millilitres,
    /// Water of this run.
    run:    Millilitres,
    /// Count at the start of this run.
    since:  u32,
}

impl Used {
    /// Begin a run at `count`.
    const fn begin(&mut self, count: u32) {
        self.before = self.total();
        self.run = Millilitres::ZERO;
        self.since = count;
    }

    /// Take the `count` of a run in `rhythm`.
    fn follow(&mut self, count: u32, rhythm: Rhythm) { self.run = rhythm.volume(count.wrapping_sub(self.since)); }

    /// Start with nothing at `count`.
    const fn new(count: u32) -> Self { Self { before: Millilitres::ZERO, run: Millilitres::ZERO, since: count } }

    /// Get the water of all runs.
    const fn total(self) -> Millilitres { self.before.saturating_add(self.run) }
}

/// Estimate of the water.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Tank {
    /// Learned content between both levels.
    contents: Contents,
    /// Water since the level became low, `None` above it.
    drained:  Option<Used>,
    /// Rhythm of the last run and its end, while pulses still come.
    late:     Option<(Rhythm, Millis)>,
    /// Water until the level is low.
    left:     Millilitres,
    /// Last moment with the tank in place.
    present:  Millis,
    /// Water since the tank was full, `None` while it is.
    used:     Option<Used>,
}

impl Tank {
    /// Get the learned content.
    pub const fn contents(&self) -> Contents { self.contents }

    /// Compute the water that is left.
    fn count(&mut self, count: u32, rhythm: Rhythm) {
        if self.left > Millilitres::ZERO
            && let Some(ref mut used) = self.used
        {
            used.follow(count, rhythm);
            self.left = self.contents.mean().saturating_sub(used.total());
        }
    }

    /// End a run in `rhythm`.
    pub const fn end(&mut self, now: Millis, rhythm: Rhythm) { self.late = Some((rhythm, now)); }

    /// Take a full tank, if it is certain.
    fn fill(&mut self, inputs: &Inputs) {
        if inputs.is_full_sure {
            self.left = self.contents.mean();
            self.used = None;
            self.drained = None;
        }
    }

    /// Finish the run before with its late pulses.
    fn finish(&mut self, count: u32) {
        let Some((rhythm, _)) = self.late.take() else { return };
        if self.used.is_some() {
            self.count(count, rhythm);
            self.recount(count);
        }
    }

    /// Learn from the first moment with a low level.
    fn learn(&mut self) {
        if self.left > Millilitres::ZERO {
            let used = self.contents.mean().saturating_sub(self.left);
            self.contents = self.contents.learned(used.saturating_add(RESERVE));
        }
        self.left = Millilitres::ZERO;
    }

    /// Create an estimate with the learned `contents` and an unknown level.
    pub const fn new(contents: Contents) -> Self {
        Self { contents, drained: None, late: None, left: Millilitres::ZERO, present: Millis::START, used: None }
    }

    /// Follow a run in `rhythm`, and get whether the water below the low level
    /// is used up, of which the run may take `reserve`.
    pub fn pump(&mut self, now: Millis, inputs: &Inputs, count: u32, rhythm: Rhythm, reserve: Millilitres) -> bool {
        self.present = now;
        if !inputs.pb12 {
            self.fill(inputs);
            return false;
        }
        if !inputs.is_water_low {
            if self.used.is_none() {
                self.used = Some(Used::new(count));
            }
            self.count(count, rhythm);
            if inputs.is_low_sure {
                self.drained = None;
            }
            return false;
        }
        if self.drained.is_none() {
            self.learn();
        }
        let drained = self.drained.get_or_insert_with(|| Used::new(count));
        drained.follow(count, rhythm);
        drained.total() >= reserve
    }

    /// Count from the water that is left, if it is known.
    fn recount(&mut self, count: u32) {
        let capacity = self.contents.mean();
        if self.left > Millilitres::ZERO && self.left < capacity {
            self.used =
                Some(Used { before: capacity.saturating_sub(self.left), run: Millilitres::ZERO, since: count });
        }
    }

    /// Get the state for the program.
    pub fn report(&self) -> report::Tank { report::Tank { capacity: self.contents.mean(), left: self.left } }

    /// Follow the levels while the pump rests.
    pub fn rest(&mut self, now: Millis, inputs: &Inputs, count: u32) {
        if self.late.is_some_and(|(_, end)| now.since(end) >= LATE) {
            self.finish(count);
        }
        if self.late.is_none() {
            self.recount(count);
        }
        if !inputs.tank {
            if now.since(self.present) >= MISSING {
                self.left = Millilitres::ZERO;
            }
            return;
        }
        self.present = now;
        if inputs.is_full_sure && inputs.is_low_sure {
            self.left = match (inputs.pb12, inputs.is_water_low) {
                (false, _) => self.contents.mean(),
                (true, true) => Millilitres::ZERO,
                (true, false) => self.left,
            };
        }
    }

    /// Replace the learned content.
    pub const fn set_contents(&mut self, contents: Contents) { self.contents = contents; }

    /// Begin a run.
    pub fn start(&mut self, now: Millis, inputs: &Inputs, count: u32) {
        self.present = now;
        self.finish(count);
        if !inputs.pb12 {
            self.fill(inputs);
            return;
        }
        if !inputs.is_water_low && inputs.is_low_sure {
            self.drained = None;
        }
        if let Some(ref mut used) = self.used {
            used.begin(count);
        }
        if let Some(ref mut drained) = self.drained {
            drained.begin(count);
        }
    }
}

#[cfg(test)] mod tests;
