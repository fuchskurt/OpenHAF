//! What a free way looks like at each height.
//!
//! The windows of the detection follow a force that grows slowly. The course of
//! the last free ways does not.

use super::{Limits, Relief};
use deskshift_model::{
    command::Direction,
    units::{Speed, Steps},
};

/// Places of a course, which cover the travel.
const PLACES: usize = 16;

/// Length of a place in steps, 4 cm.
const LENGTH: i32 = 640;

/// Values of a place: the currents of both legs and both obstacle sensors.
const VALUES: usize = 4;

/// Free ways after which a place is known.
const KNOWN: u8 = 3;

/// Values at the start that show how much the load differs.
const FIRST: u8 = 4;

/// Values in a row beyond the course that show an obstacle.
const REPEATS: u8 = 2;

/// Highest weight of what is known against a new way.
const WEIGHT: u8 = 7;

/// Currents of leg 1 and 2 and their obstacle sensors.
pub(super) type Forces = [i16; VALUES];

/// Mean forces and the number of their values.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
struct Mean {
    /// Number of values.
    count:  u8,
    /// Forces.
    forces: Forces,
}

impl Mean {
    /// Add the difference of `forces` to `base`.
    fn add(&mut self, forces: Forces, base: Forces) {
        let parts = i16::from(self.count.min(WEIGHT)).saturating_add(1);
        for ((mean, force), first) in self.forces.iter_mut().zip(forces).zip(base) {
            let step = force.saturating_sub(first).saturating_sub(*mean);
            // nonzero: at least 1
            *mean = mean.saturating_add(step.checked_div(parts).unwrap_or(0));
        }
        self.count = self.count.saturating_add(1);
    }
}

/// Forces at each place on the ways of a direction. A restart forgets them.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Course {
    /// Highest speed of the ways.
    cruise: Speed,
    /// Forces.
    places: [Mean; PLACES],
}

/// Way that the desk compares with a course.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Track {
    /// Values in a row beyond the course.
    beyond: u8,
    /// Highest speed.
    cruise: Speed,
    /// Difference to the course at the start, by another load.
    load:   Mean,
    /// This way.
    seen:   [Mean; PLACES],
}

impl Track {
    /// Whether the way has left the course.
    pub(super) const fn is_hit(&self) -> bool { self.beyond >= REPEATS }

    /// Begin a way with this highest speed.
    pub(super) fn new(cruise: Speed) -> Self {
        Self { beyond: 0, cruise, load: Mean::default(), seen: Default::default() }
    }

    /// Take the `forces` at a steady speed, with the `noise` of the sensors,
    /// and get whether they show an obstacle.
    pub(super) fn take(
        &mut self,
        (forces, noise, position): (Forces, i32, Steps),
        course: &Course,
        direction: Direction,
        limits: &Limits,
        relief: Relief,
    ) -> bool {
        let index = usize::try_from(position.get().div_euclid(LENGTH)).unwrap_or(0);
        if let Some(seen) = self.seen.get_mut(index) {
            seen.add(forces, Forces::default());
        }
        let known = course.places.get(index).filter(|place| place.count > 0 && course.cruise == self.cruise);
        let Some(&Mean { count, forces: usual }) = known else { return false };
        if self.load.count < FIRST {
            self.load.add(forces, usual);
            return false;
        }
        if count < KNOWN {
            return false;
        }
        let single = limits.way(direction).current.single.saturating_add(relief.current);
        let edge = limits.mean.max(noise).saturating_add(relief.edge);
        let sign = if direction == Direction::Up { 1_i32 } else { -1_i32 };
        let more =
            forces.iter().zip(usual).zip(self.load.forces).map(|((&force, place), first)| {
                i32::from(force).saturating_sub(place.into()).saturating_sub(first.into())
            });
        // The currents come before the sensors.
        let is_beyond = more
            .enumerate()
            .any(|(value, force)| if value < 2 { force > single } else { force.saturating_mul(sign) > edge });
        self.beyond = if is_beyond { self.beyond.saturating_add(1) } else { 0 };
        self.is_hit()
    }

    /// Add this way to the `course` if it was free. One that has left it clears
    /// it, because it may be wrong.
    pub(super) fn teach(&self, course: &mut Course) {
        let seen = self.seen.iter().filter(|place| place.count > 0).count();
        let known = course.places.iter().filter(|place| place.count > 0).count();
        // Without a common place the loads cannot be compared, and the longer
        // way counts.
        if self.load.count == 0 && seen <= known {
            return;
        }
        if self.is_hit() || self.load.count == 0 {
            *course = Course { cruise: self.cruise, ..Course::default() };
        }
        if self.is_hit() {
            return;
        }
        for (place, own) in course.places.iter_mut().zip(self.seen).filter(|&(_, own)| own.count > 0) {
            place.add(own.forces, self.load.forces);
        }
    }
}
