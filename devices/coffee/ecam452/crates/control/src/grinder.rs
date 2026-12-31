//! Grinding time from the dose, with learning.

use crate::job::{Call, Clearance, Slot};
use core::mem;
use ecam_model::{
    demand::{Grind, Order},
    report::Progress,
    settings::Grindings,
    time::Millis,
    units::Milligrams,
};

/// Shortest and longest grinding in tenths of a second.
const LIMITS: (u32, u32) = (10, 255);
/// Shortest and longest test of the grinder in milliseconds, below the limit of
/// the guard.
const TEST: (u16, u16) = (1_000, 25_500);
/// Largest dose in milligrams.
const LARGEST: u16 = 14_000;
/// Largest dose of a single coffee in milligrams.
const SINGLE: u32 = 11_400;
/// Time the grinder runs out after it is turned off, in milliseconds.
const RUN_OUT: u32 = 500;
/// Dose for an encoder edge of thickness in milligrams.
const EDGE: u16 = 237;
/// Least and most change of the time by the thickness of the last two
/// grindings, in 1/256.
const CHANGE: (u32, u32) = (225, 287);
/// Thickness from which there is coffee at all.
const THIN: u16 = 10;
/// Thickness above which the learned values cannot be right.
const THICK: u16 = 90;

/// Finished grinding whose thickness is not known yet.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Batch {
    /// Dose.
    dose: Milligrams,
    /// Rate in 1/256 encoder edges per 0.1 s.
    rate: u16,
    /// Time in tenths of a second.
    time: u8,
}

/// State of the motor.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum State {
    /// Grinds.
    Grinding {
        /// Dose, `None` for a test.
        batch: Option<Batch>,
        /// Start.
        since: Millis,
        /// Length in milliseconds.
        time:  u32,
    },
    /// Stands still.
    #[default]
    Rest,
    /// Runs out.
    RunOut {
        /// Whether the dose is ground.
        is_complete: bool,
        /// Moment it was turned off.
        since:       Millis,
    },
}

/// Grinder.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Grinder {
    /// Thickness that the last dose should have.
    expected:  u8,
    /// Last two grindings.
    grindings: Grindings,
    /// Grinding whose thickness is not known yet.
    last:      Option<Batch>,
    /// Time in milliseconds that an interrupted grinding has left.
    rest:      Option<u32>,
    /// Last job.
    slot:      Slot,
    /// State of the motor.
    state:     State,
    /// Whether the last grinding was far too thin.
    was_thin:  bool,
}

impl Grinder {
    /// Get the thickness in encoder edges that the last dose should have.
    pub(crate) const fn expected(&self) -> u8 { self.expected }

    /// Get the last two grindings.
    pub(crate) const fn grindings(&self) -> Grindings { self.grindings }

    /// Whether the motor turns.
    pub(crate) const fn is_busy(&self) -> bool { !matches!(self.state, State::Rest) }

    /// Learn the `thickness` of the last grinding in encoder edges. The first
    /// one below four fifths of its target teaches nothing, because the beans
    /// may have run out.
    pub(crate) fn learn(&mut self, thickness: u16) {
        let Some(batch) = self.last.take().filter(|_| thickness >= THIN) else { return };
        if thickness > THICK {
            self.grindings = Grindings::default();
            self.was_thin = false;
            return;
        }
        let target = batch.dose.get().wrapping_div(EDGE);
        let is_thin = thickness.saturating_mul(5) < target.saturating_mul(4);
        if is_thin && !mem::replace(&mut self.was_thin, is_thin) {
            return;
        }
        self.was_thin = is_thin;
        let Grindings { doses: [dose, _], thickness: [last, _], times: [time, _], rate: _ } = self.grindings;
        self.grindings = Grindings {
            doses:     [batch.dose, dose],
            rate:      batch.rate,
            thickness: [thickness.saturating_cast(), last],
            times:     [batch.time, time],
        };
    }

    /// Create a grinder that knows its last grindings.
    pub(crate) fn new(grindings: Grindings) -> Self { Self { grindings: checked(grindings), ..Self::default() } }

    /// Get the progress.
    pub(crate) const fn progress(&self) -> Progress { self.slot.progress() }

    /// Replace the last grindings.
    pub(crate) fn set_grindings(&mut self, grindings: Grindings) { self.grindings = checked(grindings); }

    /// Advance the job and get whether the grinder is on.
    pub(crate) fn step(&mut self, now: Millis, order: Option<Order<Grind>>, clearance: Clearance) -> bool {
        match self.slot.call(order, clearance) {
            Call::Start(task) => {
                let rest = self.rest.take();
                let planned = match task {
                    Grind::Dose(dose) => batch(&self.grindings, dose),
                    // The thickness of a grinding in two parts teaches nothing.
                    Grind::Resume | Grind::Time(_) => None,
                };
                let time = match task {
                    Grind::Dose(_) => planned.map_or(0, |known| u32::from(known.time).saturating_mul(100)),
                    Grind::Resume => rest.unwrap_or(0),
                    Grind::Time(millis) => {
                        let (shortest, longest) = TEST;
                        millis.clamp(shortest, longest).into()
                    },
                };
                if let Some(known) = planned {
                    self.expected = known.dose.get().wrapping_div(EDGE).saturating_cast();
                }
                if time == 0 {
                    self.slot.finish();
                } else {
                    self.state = State::Grinding { batch: planned, since: now, time };
                }
            },
            Call::Stop => {
                if let State::Grinding { batch: _, since, time } = self.state {
                    self.rest = Some(time.saturating_sub(now.since(since)));
                    self.state = State::RunOut { is_complete: false, since: now };
                }
            },
            Call::Continue => {},
        }
        match self.state {
            State::Grinding { batch: planned, since, time } => {
                if now.since(since) < time {
                    return true;
                }
                // The coffee of a test has no known dose.
                self.last = planned;
                self.state = State::RunOut { is_complete: true, since: now };
            },
            State::RunOut { is_complete, since } if now.since(since) >= RUN_OUT => {
                if is_complete {
                    self.slot.finish();
                }
                self.state = State::Rest;
            },
            State::Rest | State::RunOut { is_complete: _, since: _ } => {},
        }
        false
    }
}

/// Plan the grinding of `dose`, `None` if there is nothing to grind.
fn batch(last: &Grindings, dose: Milligrams) -> Option<Batch> {
    let wanted = u32::from(dose.get().min(LARGEST));
    if wanted == 0 {
        return None;
    }
    let Grindings {
        doses: [last_dose, dose_before],
        rate,
        thickness: [thick, thick_before],
        times: [time, time_before],
    } = *last;
    let sum = u32::from(thick)
        .saturating_mul(time_before.into())
        .saturating_add(u32::from(thick_before).saturating_mul(time.into()));
    let measured = sum.saturating_mul(128).checked_div(u32::from(time).saturating_mul(time_before.into())).unwrap_or(0);
    let lowest = u32::from(rate).saturating_sub(6).max(1);
    let new_rate = measured.clamp(lowest, u32::from(rate).saturating_add(6).min(510).max(lowest));
    let limit = |edges: u32| edges.checked_div(new_rate).unwrap_or(u32::MAX).min(255);
    let (shortest, longest) =
        if wanted <= SINGLE { (limit(2_560), limit(11_160)) } else { (limit(10_260), limit(23_040)) };
    let before = u32::from(last_dose.get().max(1));
    // Each share is the thickness against that of its own dose.
    let share = |edges: u8, milligrams: u16| {
        let target = u32::from(milligrams.wrapping_div(EDGE).saturating_mul(10).wrapping_div(7)).saturating_mul(360);
        u32::from(edges).saturating_mul(0x0001_0000).checked_div(target).unwrap_or(0).min(0x7FFF)
    };
    let shares = share(thick, last_dose.get()).saturating_add(share(thick_before, dose_before.get()));
    let (lower, upper) = CHANGE;
    let change = 512_u32.saturating_sub(shares).clamp(lower, upper);
    let whole = before.saturating_mul(256);
    let tenths = u32::from(time)
        .saturating_mul(wanted)
        .saturating_mul(change)
        .saturating_add(whole.wrapping_shr(1))
        .checked_div(whole)
        .unwrap_or(0);
    let (shortest_ever, longest_ever) = LIMITS;
    Some(Batch {
        dose: Milligrams::new(wanted.saturating_cast()),
        rate: new_rate.saturating_cast(),
        time: tenths.max(shortest).min(longest).clamp(shortest_ever, longest_ever).saturating_cast(),
    })
}

/// Replace `grindings` with a zero that no grinding has.
fn checked(grindings: Grindings) -> Grindings {
    let has_zero = grindings.doses.contains(&Milligrams::new(0)) || grindings.times.contains(&0) || grindings.rate == 0;
    if has_zero { Grindings::default() } else { grindings }
}

#[cfg(test)] mod tests;
