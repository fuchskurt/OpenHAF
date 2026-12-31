//! Independent supervision. It only withdraws permission.

pub mod permit;

use crate::{
    profile::Profile,
    sensors::Reading,
    stage::Output,
    window::{self, Window},
};
use deskshift_model::{
    command::Direction,
    fault::Fault,
    legs::{Leg, Legs},
    time::{Moment, Span},
    units::{Duty, Level, Steps},
};
use permit::Permit;

/// Limits of the guard.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Limits {
    /// Frames without a state of the Hall sensors.
    pub blind:    u16,
    /// Sum of both currents.
    pub combined: Level,
    /// Distance of both legs.
    pub crooked:  u32,
    /// Current of a motor.
    pub current:  Level,
    /// Steps in 100 ms of a leg that is too fast.
    pub fast:     u32,
    /// Distance of both legs while they look for the reference.
    pub leveling: u32,
    /// Steps behind the end of the travel at which the desk may not go on.
    pub overrun:  u32,
    /// Steps against the motor.
    pub reverse:  u32,
    /// Jumps of the Hall sensors.
    pub skips:    u8,
    /// Time after the start in which a leg has to move.
    pub start:    Span,
    /// Steps in 100 ms of a leg that stands.
    pub still:    u32,
}

/// What the desk is doing, which changes the limits.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Purpose {
    /// It looks for its reference. The positions count from the start.
    Homing,
    /// It pushes the legs against their lower ends.
    Landing,
    /// It moves between the ends of its travel.
    #[default]
    Travel,
}

/// What the guard sees.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Evidence {
    /// Time of the measurement.
    pub at:        Moment,
    /// Fault that the desk has found itself.
    pub complaint: Option<Fault>,
    /// Outputs that are really on.
    pub output:    Output,
    /// Purpose of the movement.
    pub purpose:   Purpose,
    /// Measurement.
    pub reading:   Reading,
}

/// Movement of a leg while the enable line is high.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Track {
    /// Furthest position in the direction of the motor.
    furthest:  Steps,
    /// Whether the leg has moved since the last change of `is_on`.
    has_moved: bool,
    /// Whether the motor has a duty.
    is_on:     bool,
    /// Last change of `is_on`.
    since:     Moment,
    /// Position at that time.
    start:     Steps,
    /// Last positions.
    window:    Window,
}

impl Track {
    /// Judge a leg at `position` whose motor has this `duty`.
    ///
    /// A leg without a duty is watched, too, because a broken line turns its
    /// motor on.
    fn check(
        &mut self,
        now: Moment,
        leg: Leg,
        (direction, duty): (Direction, Duty),
        position: Steps,
        limits: &Limits,
        purpose: Purpose,
    ) -> Option<Fault> {
        let is_on = duty != Duty::OFF;
        if is_on != self.is_on {
            *self = Self { has_moved: false, is_on, since: now, start: position, ..*self };
        }
        if position.way(direction, self.furthest) == 0 {
            self.furthest = position;
        }
        self.has_moved |= self.start.way(direction, position) > limits.reverse;
        if position.way(direction, self.furthest) > limits.reverse {
            return Some(Fault::WrongWay(leg));
        }
        let way = self.window.add(now, position)?;
        let time = now.since(self.since);
        let is_still = way <= limits.still;
        let is_armed = time >= limits.start || is_on && self.has_moved && time >= window::LENGTH;
        if way >= limits.fast || is_armed && !is_on && !is_still {
            Some(Fault::Speed(leg))
        } else if is_armed && is_on && is_still && purpose != Purpose::Landing {
            Some(Fault::Stall(leg))
        } else {
            None
        }
    }

    /// Start with an enable line that is high.
    const fn new(now: Moment, position: Steps) -> Self {
        Self {
            furthest:  position,
            has_moved: false,
            is_on:     false,
            since:     now,
            start:     position,
            window:    Window::new(now),
        }
    }
}

/// Movement of the desk.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Watched {
    /// Direction of the motors.
    direction: Direction,
    /// Tilt at the start.
    tilt:      i32,
    /// Legs.
    tracks:    Legs<Track>,
}

/// Time for which a motor has worked without a movement of its leg, over any
/// number of movements.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
struct Idle {
    /// Steps of the leg at the last movement that counts.
    from:  Steps,
    /// Steps of the other leg at that time.
    other: Steps,
    /// Time with a duty since then.
    time:  Span,
}

impl Idle {
    /// Add the time `passed` with a duty.
    const fn add(&mut self, passed: Span, (travelled, other): (Steps, Steps), limits: &Limits) {
        if travelled.apart(self.from) > limits.still {
            *self = Self::new(travelled, other);
        }
        self.time = self.time.saturating_add(passed);
    }

    /// Whether the leg stands while the `other` one moves. Movements that are
    /// too short for both legs show nothing.
    fn is_standing(self, other: Steps, limits: &Limits) -> bool {
        self.time >= limits.start && other.apart(self.other) > limits.reverse
    }

    /// Start at these steps of the leg and the `other` one.
    const fn new(from: Steps, other: Steps) -> Self { Self { from, other, time: Span::ZERO } }
}

/// Resting legs, whose motors nobody has turned on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Rest {
    /// Time since when the outputs rest.
    since:   Moment,
    /// Last steps of both legs.
    windows: Legs<Window>,
}

impl Rest {
    /// Judge legs that should stand. They may still run on at first.
    fn check(&mut self, now: Moment, purpose: Purpose, limits: &Limits, reading: &Reading) -> Option<Fault> {
        let ways = Legs {
            one: self.windows.one.add(now, reading.travelled.one),
            two: self.windows.two.add(now, reading.travelled.two),
        };
        if now.since(self.since) < limits.start {
            return None;
        }
        let is_moving = |&way: &Option<u32>| way.is_some_and(|steps| steps > limits.reverse);
        let is_crooked =
            purpose == Purpose::Travel && reading.positions.one.apart(reading.positions.two) > limits.crooked;
        ways.find(is_moving).map(Fault::Speed).or_else(|| is_crooked.then_some(Fault::Crooked))
    }

    /// Begin a rest.
    const fn new(now: Moment) -> Self { Self { since: now, windows: Legs::both(Window::new(now)) } }
}

/// Supervisor of the motors.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Guard {
    /// Latched fault.
    fault:   Option<Fault>,
    /// Motors whose legs stand.
    idle:    Legs<Idle>,
    /// Legs while the outputs rest.
    rest:    Option<Rest>,
    /// Time of the last frame.
    seen:    Moment,
    /// Difference of the counted ways of both legs on a level desk. A lost
    /// reference does not change it, so that searches do not add up to a tilt.
    skew:    i32,
    /// Running movement.
    watched: Option<Watched>,
}

impl Guard {
    /// Clear the fault.
    #[inline]
    pub fn acknowledge(&mut self) { *self = Self { seen: self.seen, skew: self.skew, ..Self::default() }; }

    /// Check the desk, for each frame, and get the next permit.
    #[inline]
    pub fn check(&mut self, profile: &Profile, seen: &Evidence) -> Permit {
        let limits = &profile.guard;
        let Evidence { at: now, complaint, output, purpose, reading } = *seen;
        let fault = complaint
            .or_else(|| sensors(limits, &reading))
            .or_else(|| self.follow(now, output, purpose, limits, &reading));
        // The first fault stays.
        self.fault = self.fault.or(fault);
        let has_way = |direction: Direction| {
            let end = profile.travel.end(direction).onward(direction, limits.overrun);
            let is_within = reading.positions.all(|position| position.way(direction, end) > 0);
            self.fault.is_none() && reading.is_ready && (purpose != Purpose::Travel || is_within)
        };
        Permit::new(now, has_way(Direction::Down), has_way(Direction::Up))
    }

    /// Latch a `fault` that is found elsewhere.
    #[inline]
    pub fn fail(&mut self, fault: Fault) { self.fault = self.fault.or(Some(fault)); }

    /// Get the latched fault.
    #[inline]
    #[must_use = "the fault is only read"]
    pub const fn fault(&self) -> Option<Fault> { self.fault }

    /// Judge a `reading` with these outputs.
    fn follow(
        &mut self,
        now: Moment,
        output: Output,
        purpose: Purpose,
        limits: &Limits,
        reading: &Reading,
    ) -> Option<Fault> {
        let passed = now.since(self.seen);
        self.seen = now;
        let positions = reading.positions;
        let ways = reading.travelled.difference();
        if purpose == Purpose::Travel {
            self.skew = ways.saturating_sub(positions.difference());
        }
        if output != Output::Rest {
            self.rest = None;
        }
        let Output::Drive(direction, duties) = output else {
            self.watched = None;
            if output != Output::Rest {
                return None;
            }
            return self.rest.get_or_insert_with(|| Rest::new(now)).check(now, purpose, limits, reading);
        };
        let tilt = ways.saturating_sub(self.skew);
        let known = self.watched.take().filter(|known| known.direction == direction);
        let mut watched = known.unwrap_or_else(|| Watched {
            direction,
            tilt,
            tracks: positions.map(|position| Track::new(now, position)),
        });
        // The filter still shows the current of a motor that is off already.
        let powered = reading
            .currents
            .zip(duties)
            .map(|(current, duty)| if duty == Duty::OFF { Level::default() } else { current });
        let mut fault = currents(limits, powered);
        for (leg, track, duty, position) in [
            (Leg::One, &mut watched.tracks.one, duties.one, positions.one),
            (Leg::Two, &mut watched.tracks.two, duties.two, positions.two),
        ] {
            let found = track.check(now, leg, (direction, duty), position, limits, purpose);
            fault = fault.or(found);
        }
        let Legs { one, two } = reading.travelled;
        for (idle, duty, travelled, other) in
            [(&mut self.idle.one, duties.one, one, two), (&mut self.idle.two, duties.two, two, one)]
        {
            match (purpose, duty) {
                (Purpose::Landing, _) => *idle = Idle::new(travelled, other),
                (Purpose::Homing | Purpose::Travel, Duty::OFF) => {},
                (Purpose::Homing | Purpose::Travel, _) => idle.add(passed, (travelled, other), limits),
            }
        }
        let is_standing =
            Legs { one: self.idle.one.is_standing(two, limits), two: self.idle.two.is_standing(one, limits) };
        fault = fault.or_else(|| is_standing.find(|&stands| stands).map(Fault::Stall));
        let is_crooked = match purpose {
            Purpose::Travel => positions.one.apart(positions.two) > limits.crooked,
            // A desk that is too crooked may still become level. Its legs do
            // not start at the same moment.
            Purpose::Homing | Purpose::Landing => {
                let start = watched.tilt.unsigned_abs().saturating_add(limits.reverse);
                tilt.unsigned_abs() > limits.leveling.max(start)
            },
        };
        self.watched = Some(watched);
        fault.or_else(|| is_crooked.then_some(Fault::Crooked))
    }
}

/// Judge the currents of both motors.
fn currents(limits: &Limits, currents: Legs<Level>) -> Option<Fault> {
    if let Some(leg) = currents.find(|&current| current > limits.current) {
        return Some(Fault::Overcurrent(leg));
    }
    let sum = currents.one.get().saturating_add(currents.two.get());
    (sum > limits.combined.get()).then_some(Fault::CombinedCurrent)
}

/// Judge the Hall sensors, which have to work at rest, too.
fn sensors(limits: &Limits, reading: &Reading) -> Option<Fault> {
    let blind = reading.blind.find(|&frames| frames > limits.blind).map(Fault::Sensor);
    blind.or_else(|| reading.skips.find(|&skips| skips > limits.skips).map(Fault::Position))
}
