//! Writing of changed parameters.

#[cfg(test)] pub(crate) mod tests;

use crate::{
    groups::Groups,
    image::Section,
    page::{Copies, Map, PAGE_LENGTH, Page, Stamp},
    parameters::{Condition, Parameters},
    table::GROUPS,
};
use ecam_model::{
    checksum::Checksum,
    report::{Progress, Report},
    settings::Storage,
    time::Millis,
    view::View,
};

/// Attempts with a group, each with another page. Afterwards only a new change
/// starts the group again.
const ATTEMPTS: u8 = 10;

/// Time in milliseconds in which changes are collected.
const DELAY: u32 = 200;

/// Whether the program lets the EEPROM be used.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[expect(clippy::exhaustive_enums, reason = "there is no other access")]
pub enum Access {
    /// Reads and writes are possible.
    Free,
    /// A program or an actuator works. All changes wait.
    Later,
}

impl Access {
    /// Get whether the EEPROM may be used. No write delays a program or an
    /// actuator.
    #[inline]
    #[must_use = "the access controls the writer"]
    pub fn new(report: &Report, view: &View) -> Self {
        let is_working =
            [report.brew, report.grinder, report.pump].iter().any(|one| matches!(one, Progress::Running(_)));
        if is_working || view.defers_storage { Self::Later } else { Self::Free }
    }
}

/// What to do next with the EEPROM.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[expect(clippy::exhaustive_enums, reason = "the firmware does each of them")]
pub enum Step {
    /// Read the section, then call [`Writer::receive`].
    Read(Section),
    /// Nothing until this time or the next change.
    Wait(Option<Millis>),
    /// Write the page and wait for its end, then call [`Writer::finish`].
    Write(Page),
}

/// State of the values of a group.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    /// They have changed and are written at this time.
    Changed(Millis),
    /// The EEPROM does not take them.
    Lost,
    /// One page has them, and a second one is missing.
    Once,
    /// Two pages have them.
    Stored,
}

/// State of a group.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Plan {
    /// Whether the last attempts failed.
    is_failed: bool,
    /// State of the values.
    state:     State,
}

/// Page that is being written.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Job {
    /// Failures so far.
    failures:   u8,
    /// Whether the page is written and has to be read back.
    is_written: bool,
    /// Page.
    page:       Page,
    /// Its place.
    place:      u8,
    /// Its values.
    stamp:      Stamp,
}

/// Writes changed groups. Each page goes to a place without current values, and
/// the last values stay until the new ones were read back, so that a loss of
/// the supply loses nothing that was stored.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Writer {
    /// Current page.
    job:   Option<Job>,
    /// Places of all pages.
    map:   Map,
    /// State of all groups.
    plans: [Plan; GROUPS],
}

impl Writer {
    /// Take the changes, with which the values of the current page are old.
    fn collect(&mut self, now: Millis, changes: Groups) {
        for (number, plan) in (0..).zip(&mut self.plans).filter(|&(number, _)| changes.contains(number)) {
            if !matches!(plan.state, State::Changed(_)) {
                plan.state = State::Changed(now.after(DELAY));
            }
            let _old = self.job.take_if(|job| job.stamp.group == number);
        }
    }

    /// Get the time of the next change to write.
    fn due(&self) -> Option<Millis> {
        let times = self.plans.iter().filter_map(|plan| match plan.state {
            State::Changed(due) => Some(due),
            State::Lost | State::Once | State::Stored => None,
        });
        times.min()
    }

    /// Count a failure of the current page. The next attempt takes another
    /// place, until there were too many.
    fn fail(&mut self) {
        let Some(job) = self.job.take() else { return };
        let failures = job.failures.saturating_add(1);
        if let Some(place) = self.map.vacancy().filter(|_| failures < ATTEMPTS) {
            self.job = Some(Job { failures, is_written: false, page: job.page.at(place), place, stamp: job.stamp });
        } else {
            self.plan(job.stamp.group, Plan { is_failed: true, state: State::Lost });
        }
    }

    /// Handle the end of a write.
    #[inline]
    pub fn finish(&mut self, is_written: bool) {
        if !is_written {
            self.fail();
        } else if let Some(job) = self.job.as_mut() {
            job.is_written = true;
        } else {
            // The page was broken off.
        }
    }

    /// Whether two pages do not have all values yet, except those that were
    /// given up.
    #[inline]
    #[must_use = "the state is only read"]
    pub fn is_open(&self) -> bool {
        self.plans.iter().any(|plan| matches!(plan.state, State::Changed(_) | State::Once))
    }

    /// Create a writer for an EEPROM with this `map`. It writes each group that
    /// has no two pages.
    #[inline]
    #[must_use = "the writer has to be asked for its steps"]
    pub fn new(now: Millis, map: Map) -> Self {
        let plans = map.copies().map(|copies| Plan {
            is_failed: false,
            state:     match copies {
                Copies::None => State::Changed(now.after(DELAY)),
                Copies::One => State::Once,
                Copies::Two => State::Stored,
            },
        });
        Self { job: None, map, plans }
    }

    /// Set the plan of `group`.
    fn plan(&mut self, group: u8, plan: Plan) {
        for into in self.plans.iter_mut().skip(group.into()).take(1) {
            *into = plan;
        }
    }

    /// Handle the bytes of a page that was read back, `None` if it could not be
    /// read.
    #[inline]
    pub fn receive(&mut self, bytes: Option<&[u8]>) {
        let Some(job) = self.job.take_if(|job| bytes.is_some_and(|found| found == job.page.bytes())) else {
            self.fail();
            return;
        };
        self.map.keep(job.place, job.stamp);
        let is_first = self.plans.get(usize::from(job.stamp.group)).is_some_and(|plan| plan.state != State::Once);
        let state = if is_first { State::Once } else { State::Stored };
        self.plan(job.stamp.group, Plan { is_failed: false, state });
    }

    /// Start the next page. A first page goes before each second one.
    fn start<C>(&mut self, now: Millis, parameters: &Parameters, checksum: &mut C)
    where
        C: Checksum,
    {
        let find = |copies: Copies| {
            (0..).zip(&self.plans).find_map(|(group, plan)| {
                let is_next = match plan.state {
                    State::Changed(due) => copies == Copies::None && due <= now,
                    State::Once => copies == Copies::One,
                    State::Lost | State::Stored => false,
                };
                is_next.then_some((group, copies))
            })
        };
        let Some((group, copies)) = find(Copies::None).or_else(|| find(Copies::One)) else { return };
        let Some((stamp, place)) = self.map.stamp(group, copies).zip(self.map.vacancy()) else {
            self.plan(group, Plan { is_failed: true, state: State::Lost });
            return;
        };
        let page = Page::new(place, stamp, parameters, checksum);
        self.job = Some(Job { failures: 0, is_written: false, page, place, stamp });
    }

    /// Report a failure even after the writer has stopped trying.
    #[inline]
    #[must_use = "the state is only read"]
    pub fn status(&self, parameters: &Parameters) -> Storage {
        if parameters.condition() != Condition::Complete {
            Storage::ReadOnly
        } else if self.is_open() || parameters.has_changes() {
            Storage::Pending
        } else if parameters.is_faulty() || self.plans.iter().any(|plan| plan.is_failed) {
            Storage::Failed
        } else {
            Storage::Stored
        }
    }

    /// Get the next step. An EEPROM that could not be read completely or that
    /// belongs to another machine is never written.
    #[inline]
    #[must_use = "the step has to be done"]
    pub fn step<C>(&mut self, now: Millis, access: Access, parameters: &mut Parameters, checksum: &mut C) -> Step
    where
        C: Checksum,
    {
        let changes = parameters.take_changes();
        if parameters.condition() != Condition::Complete {
            return Step::Wait(None);
        }
        self.collect(now, changes);
        if access == Access::Later {
            self.job = None;
            return Step::Wait(None);
        }
        if self.job.is_none() {
            self.start(now, parameters, checksum);
        }
        parameters.set_faulty(self.plans.iter().any(|plan| plan.is_failed));
        match self.job.as_ref() {
            Some(job) if job.is_written => {
                Step::Read(Section { address: job.page.address(), length: PAGE_LENGTH.saturating_cast() })
            },
            Some(job) => Step::Write(job.page),
            None => Step::Wait(self.due()),
        }
    }
}
