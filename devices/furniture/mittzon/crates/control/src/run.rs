//! One movement with both motors.

use crate::{
    obstacle::{
        Detector,
        course::Course,
        observer::{Normal, Observer},
        start::{End, Kind, Lessons},
    },
    pace::{Pace, Strain},
    profile::Profile,
    sensors::Reading,
    speed::{INTERVAL, Model, Regulator},
    window::Window,
};
use deskshift_model::{
    command::Direction,
    legs::{Leg, Legs},
    observation::Refusal,
    settings::Sensitivity,
    time::{Moment, Span},
    units::{Duty, Level, Speed, Steps},
};

/// Time after the start in which the currents do not show the end of a leg.
const ONSET: Span = Span::from_millis(50);

/// Time after the start in which a strain only holds the speed, because it does
/// not show what the speed needs.
const ONRUSH: Span = Span::from_millis(500);

/// Time in which the duty falls to 0 after a stop from a speed of one step per
/// second, in microseconds: 0.6 s from 600 steps per second.
const STOP: u32 = 1_000;

/// Time in which the duty falls to 0 at a height.
const ARRIVE: Span = Span::from_millis(120);

/// Time without a step after which a leg stands while its duty falls, shorter
/// than the window of the guard.
const STANDING: Span = Span::from_millis(40);

/// Steps more than the guard allows a leg that stands, which show it before the
/// guard does. The lowest speed makes 9 steps in the same time.
const EARLY: u32 = 1;

/// Parts of a fade, whose square stays within 32 bits.
const PARTS: u32 = 1_000;

/// End of the duty of a leg.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Fade {
    /// Duty at the beginning.
    from:   Duty,
    /// Beginning.
    since:  Moment,
    /// Time until the duty is 0.
    within: Span,
}

impl Fade {
    /// Get the duty, which falls slowly at first and at the end.
    fn duty(self, now: Moment) -> Duty {
        let passed = now.since(self.since).micros().div_euclid(PARTS);
        let share = passed.saturating_mul(PARTS).checked_div(self.within.micros().div_euclid(PARTS)).unwrap_or(PARTS);
        let left = PARTS.saturating_sub(share);
        // 3 x² - 2 x³
        let square = left.saturating_mul(left).div_euclid(PARTS);
        let part =
            square.saturating_mul(PARTS.saturating_mul(3).saturating_sub(left.saturating_mul(2))).div_euclid(PARTS);
        Duty::new(u32::from(self.from.get()).saturating_mul(part).div_euclid(PARTS).saturating_cast())
    }

    /// Whether the duty is 0 at the latest after the time `within`.
    fn is_over(self, now: Moment, within: Span) -> bool { now.after(within) >= self.since.after(self.within) }
}

/// What a movement is for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Goal {
    /// Go near the lower ends, whose place is known, before the search.
    Descend,
    /// Lift a desk without a reference off what is below it.
    Escape,
    /// Push the legs against their lower ends.
    Land,
    /// Lift the legs from their lower ends to the travel.
    Raise,
    /// Back off from an obstacle.
    Retreat,
    /// Give back a part of the way down, because the desk may not lift for this
    /// reason.
    Return(Refusal),
    /// Lift the legs a little, which shows that their sensors work.
    Rise,
    /// Move within the travel.
    Travel,
}

impl Goal {
    /// Whether the motors push only gently.
    pub const fn is_gentle(self) -> bool { self.is_search() || matches!(self, Self::Escape) }

    /// Whether the movement needs no position, because it looks for the
    /// reference.
    pub const fn is_homing(self) -> bool { matches!(self, Self::Land | Self::Raise | Self::Rise) }

    /// Whether the search for the reference begins or goes on with it.
    pub const fn is_search(self) -> bool { self.is_homing() || matches!(self, Self::Descend) }

    /// Whether the legs may meet their ends.
    pub const fn may_land(self) -> bool { matches!(self, Self::Land | Self::Rise) }
}

/// How soon a movement stops.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Urgency {
    /// As soon as the duty may fall, because the user wants it.
    Quick,
    /// On a soft curve.
    Soft,
}

/// Way of a movement.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Route {
    /// Direction.
    pub direction: Direction,
    /// What it is for.
    pub goal:      Goal,
    /// End.
    pub target:    Steps,
}

/// Next step of a movement.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Progress {
    /// The motors get these duties.
    Drive(Legs<Duty>),
    /// Both legs are at their ends.
    End,
    /// This leg stands on the way, or its sensors are dead.
    Held(Leg),
    /// Something is in the way.
    Obstacle,
    /// The desk has slowed down after [`Run::stop`].
    Stopped,
}

/// Search for the end of a leg.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Landing {
    /// Whether the leg is at its end.
    is_down: bool,
    /// Position at the start.
    start:   Steps,
    /// Last positions.
    window:  Window,
}

/// Running movement.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Run {
    /// Highest speed at the start.
    cruise:      Speed,
    /// Obstacle detection.
    detector:    Detector,
    /// Duties.
    duties:      Legs<Duty>,
    /// Ends of the duties.
    fades:       Legs<Option<Fade>>,
    /// Whether the user wants the present stop to be quick.
    is_hurried:  bool,
    /// Whether the desk stops before its target.
    is_stopping: bool,
    /// Ends of the legs.
    landings:    Legs<Landing>,
    /// Highest duty, which falls when a leg meets its end.
    most:        Duty,
    /// Time of the next step of the regulators.
    next:        Moment,
    /// Load at the start.
    observer:    Observer,
    /// Speeds of a faster start for legs that still stand, `None` if the desk
    /// is fast enough itself.
    opening:     Option<Pace>,
    /// Speeds.
    pace:        Pace,
    /// Regulators.
    regulators:  Legs<Regulator>,
    /// Way.
    route:       Route,
    /// Start.
    since:       Moment,
    /// Time in which a stop takes the duty away.
    stop:        Span,
}

impl Run {
    /// Aim with these additions to the way on which each leg runs on.
    pub const fn aim(&mut self, runs: Legs<i32>) { self.pace.aim(runs); }

    /// Compare the start with the known ones of `lessons`.
    pub fn compare(&mut self, profile: &Profile, lessons: &Lessons, rest: Legs<Level>, kind: Kind) {
        self.detector.compare(&profile.obstacle, lessons, rest, kind);
    }

    /// Let the duties of the legs fall that are at their `ends`, or of both for
    /// a stop, and end the movement when both are off.
    fn fade(&mut self, now: Moment, ends: Legs<bool>) -> Progress {
        if self.is_hurried {
            self.is_hurried = false;
            self.fades = self.fades.map(|fade| fade.filter(|known| known.is_over(now, self.stop)));
        }
        let (is_stopping, within) = (self.is_stopping, if self.is_stopping { self.stop } else { ARRIVE });
        for (fade, duty, is_end, regulator) in [
            (&mut self.fades.one, &mut self.duties.one, ends.one, &self.regulators.one),
            (&mut self.fades.two, &mut self.duties.two, ends.two, &self.regulators.two),
        ] {
            if is_end || is_stopping {
                let known = *fade.get_or_insert(Fade { from: *duty, since: now, within });
                *duty = if regulator.rest(now) >= STANDING { Duty::OFF } else { known.duty(now).min(*duty) };
            }
        }
        match (self.fades.all(Option::is_some) && self.duties == Legs::both(Duty::OFF), is_stopping) {
            (false, _) => Progress::Drive(self.duties),
            (true, false) => Progress::End,
            (true, true) => Progress::Stopped,
        }
    }

    /// Compare the way with the course of the last ones of this highest speed.
    pub fn follow(&mut self, cruise: Speed) { self.detector.follow(cruise); }

    /// Get a leg that has moved and stands before its end.
    fn held(&mut self, profile: &Profile, now: Moment, positions: Legs<Steps>, ends: Legs<bool>) -> Option<Leg> {
        let limits = &profile.guard;
        self.landings.one.window.add(now, positions.one);
        self.landings.two.window.add(now, positions.two);
        let most = limits.still.saturating_add(EARLY);
        self.landings.zip(self.ways(positions).zip(ends)).find(|&(landing, (way, is_end))| {
            !is_end && way > limits.reverse && landing.window.recent().is_some_and(|last| last <= most)
        })
    }

    /// Whether a leg needs much more than its known duty.
    pub fn is_forced(&self) -> bool { self.regulators.find(Regulator::is_forced).is_some() }

    /// Whether the speed stays the same.
    fn is_steady(&self) -> bool { !self.is_stopping && self.pace.is_steady() }

    /// Whether the desk slows down to stop.
    pub const fn is_stopping(&self) -> bool { self.is_stopping }

    /// Whether a strain keeps the desk from its speed.
    pub fn is_strained(&self) -> bool { self.pace.is_strained() }

    /// Whether a leg meets its end.
    fn land(&mut self, profile: &Profile, now: Moment, reading: &Reading, idle: Level) {
        let values = &profile.homing;
        let is_dipping = reading.supply <= idle.percent(values.dip);
        let elapsed = now.since(self.since);
        for (landing, position, current) in [
            (&mut self.landings.one, reading.positions.one, reading.currents.one),
            (&mut self.landings.two, reading.positions.two, reading.currents.two),
        ] {
            let has_force = current >= values.current || current >= values.gentle && is_dipping;
            let has_moved = landing.start.apart(position) > profile.guard.reverse;
            let is_armed = has_moved || elapsed >= profile.guard.start;
            let is_still = landing.window.add(now, position).is_some_and(|way| way <= profile.guard.still);
            landing.is_down |= elapsed >= ONSET && has_force || is_armed && is_still;
        }
    }

    /// Add this way to its `course` if it was free to its end, or clear it if
    /// the way has left it.
    pub fn learn(&self, course: &mut Course, normal: &mut Normal, end: End) {
        let is_free = end == End::Free && !self.is_stopping;
        self.observer.teach(normal, is_free);
        if self.detector.has_left() || is_free {
            self.detector.learn(course);
        }
    }

    /// Go on at most as fast as `cruise`, but not in the search for the
    /// reference.
    pub fn limit(&mut self, profile: &Profile, cruise: Speed) {
        if !self.route.goal.is_homing() && self.pace.limit(&profile.pacing, cruise) {
            self.detector.lose();
        }
    }

    /// Get the duties that have moved the legs, `None` until both have moved.
    pub fn loose(&self) -> Option<Legs<Duty>> {
        Some(Legs { one: self.regulators.one.loose()?, two: self.regulators.two.loose()? })
    }

    /// Get the speeds of a faster start for the legs that still stand. The
    /// lowest ones would not give a loaded leg its duty in time.
    fn loosen(
        &mut self,
        profile: &Profile,
        positions: Legs<Steps>,
        strain: Strain,
        speeds: Legs<Speed>,
    ) -> Legs<Speed> {
        let stands = Legs { one: self.regulators.one.loose(), two: self.regulators.two.loose() };
        if stands.all(Option::is_some) {
            self.opening = None;
        }
        let Some(ref mut opening) = self.opening else { return speeds };
        let Legs { one, two } = opening.step(&profile.pacing, positions, strain);
        let faster = one.max(two);
        stands.zip(speeds).map(|(known, own)| if known.is_none() { own.max(faster) } else { own })
    }

    /// Start a movement at these `positions`, at most as fast as `cruise`.
    pub fn new(profile: &Profile, now: Moment, route: Route, positions: Legs<Steps>, cruise: Speed) -> Self {
        let speed = if route.goal.is_homing() { profile.homing.speed } else { cruise };
        // A leg that something holds may be the higher one, whose speed is the
        // lowest.
        let is_slow = match route.goal {
            Goal::Travel => speed < profile.homing.speed,
            Goal::Escape | Goal::Retreat | Goal::Return(_) => true,
            Goal::Descend | Goal::Land | Goal::Raise | Goal::Rise => false,
        };
        let pace = |most| Pace::new(&profile.pacing, route.direction, route.target, most);
        let landing = |start| Landing { is_down: false, start, window: Window::new(now) };
        Self {
            cruise: speed,
            detector: Detector::new(now, route.direction),
            duties: Legs::both(Duty::OFF),
            fades: Legs::both(None),
            is_hurried: false,
            is_stopping: false,
            landings: positions.map(landing),
            most: if route.goal.is_gentle() { profile.duties.homing } else { profile.duties.most },
            next: now,
            observer: Observer::default(),
            opening: is_slow.then(|| pace(profile.homing.speed)),
            pace: pace(speed),
            regulators: Legs::default(),
            route,
            since: now,
            stop: ARRIVE,
        }
    }

    /// Compare the load at the start with what is `normal`.
    pub fn observe(&mut self, normal: Normal) { self.observer = Observer::new(normal); }

    /// Begin with most of the duties that have moved the legs before, and with
    /// what the desk knows of the legs.
    pub fn push(&mut self, profile: &Profile, duties: Legs<Duty>, models: Legs<Model>) {
        let is_known = models.all(|model| model.is_driven(profile.pacing.slowest));
        self.regulators = duties
            .zip(models)
            .map(|(duty, model)| Regulator::new(duty, if is_known { model } else { Model::default() }));
    }

    /// Go on to another `target`, and get whether that is possible.
    pub fn redirect(&mut self, profile: &Profile, positions: Legs<Steps>, target: Steps) -> bool {
        let is_possible = !self.is_stopping && self.pace.redirect(&profile.pacing, positions, target);
        if is_possible {
            self.route.target = target;
        }
        is_possible
    }

    /// Get the way.
    pub const fn route(&self) -> Route { self.route }

    /// Add the speeds and duties of this way to the `models`.
    pub fn show(&self, models: &mut Legs<Model>) {
        models.one.learn(&self.regulators.one);
        models.two.learn(&self.regulators.two);
    }

    /// Get the start.
    pub const fn since(&self) -> Moment { self.since }

    /// Get the speeds of both legs.
    pub const fn speeds(&self) -> Legs<Speed> {
        Legs { one: self.regulators.one.speed(), two: self.regulators.two.speed() }
    }

    /// Take a `reading` and get the next duties.
    pub fn step(
        &mut self,
        profile: &Profile,
        now: Moment,
        reading: &Reading,
        idle: Level,
        sensitivity: Sensitivity,
        course: &Course,
    ) -> Progress {
        let goal = self.route.goal;
        let mut is_there = self.pace.is_there(&profile.pacing, reading.positions);
        let mut ends = self.pace.reached();
        if goal.may_land() {
            self.land(profile, now, reading, idle);
            ends = ends.zip(self.landings).map(|(is_reached, landing)| is_reached || landing.is_down);
            is_there = ends.all(|&is_end| is_end);
        }
        if goal == Goal::Descend && !self.is_stopping {
            self.land(profile, now, reading, idle);
            // A leg that is there stands, too, while the other one goes on.
            if self.landings.zip(ends).find(|&(landing, is_reached)| landing.is_down && !is_reached).is_some() {
                return Progress::Obstacle;
            }
        }
        if is_there && goal.may_land() && !self.is_stopping {
            return Progress::End;
        }
        if !goal.is_homing()
            && self.detector.take(now, reading, self.is_steady(), course, &profile.obstacle, sensitivity)
        {
            return Progress::Obstacle;
        }
        self.regulators.one.watch(now, self.route.direction, reading.positions.one);
        self.regulators.two.watch(now, self.route.direction, reading.positions.two);
        if goal == Goal::Travel
            && !self.is_stopping
            && let Some(leg) = self.held(profile, now, reading.positions, ends)
        {
            return Progress::Held(leg);
        }
        if now >= self.next && !self.is_stopping {
            self.next = now.after(INTERVAL);
            let strain = match self.strain(profile, now, reading, idle) {
                // Legs that begin to move take more than their speed needs.
                Strain::Excess if now.since(self.since) < ONRUSH => Strain::Full,
                strain @ (Strain::Excess | Strain::Full | Strain::Loaded | Strain::None | Strain::Spare) => strain,
            };
            let wanted = self.pace.step(&profile.pacing, reading.positions, strain);
            let speeds = self.loosen(profile, reading.positions, strain, wanted);
            if self.is_strained() {
                self.detector.lose();
            }
            if self.pace.is_braking() {
                self.detector.cut();
            }
            if goal.is_search() && reading.currents.find(|&current| current > profile.homing.freeze).is_some() {
                self.most = self.most.min(self.duties.one.max(self.duties.two));
            }
            let is_soft = now.since(self.since) < profile.duties.soft;
            let most = if is_soft { self.most.min(profile.duties.start) } else { self.most };
            let direction = self.route.direction;
            let Legs { one, two } = reading.positions;
            let waits = self.waits(profile, reading.positions);
            if waits != Legs::both(false) {
                // The start of a leg that has waited looks like an obstacle.
                self.detector = Detector::new(now, direction);
            }
            let range = [profile.pacing.slowest, self.cruise];
            let drive = |is_waiting: bool, regulator: &mut Regulator, speed: Speed, position: Steps, is_end: bool| {
                if is_waiting {
                    // It starts softly again.
                    *regulator = Regulator::default();
                    regulator.watch(now, direction, position);
                    Duty::OFF
                } else {
                    let before = regulator.duty();
                    let duty = regulator.step(now, (direction, speed), position, most);
                    if !is_end {
                        regulator.note(before, speed, range);
                    }
                    duty
                }
            };
            let last = self.duties;
            self.duties = Legs {
                one: drive(waits.one, &mut self.regulators.one, speeds.one, one, ends.one),
                two: drive(waits.two, &mut self.regulators.two, speeds.two, two, ends.two),
            };
            if goal == Goal::Travel && self.is_forced() {
                return Progress::Obstacle;
            }
            // Later the detection has a window of this movement.
            let real = self.speeds();
            if goal == Goal::Travel
                && self.detector.is_starting()
                && self.observer.take(reading, last, real, speeds, profile.pacing.slowest)
            {
                return Progress::Obstacle;
            }
        }
        if goal.may_land() && !self.is_stopping {
            self.duties = self.duties.zip(ends).map(|(duty, is_end)| if is_end { Duty::OFF } else { duty });
            return Progress::Drive(self.duties);
        }
        self.fade(now, ends)
    }

    /// Slow down and stop. A quick stop also shortens a soft one.
    pub fn stop(&mut self, urgency: Urgency) {
        if self.is_stopping {
            if urgency == Urgency::Quick && self.stop > ARRIVE {
                self.stop = ARRIVE;
                self.is_hurried = true;
            }
        } else {
            self.is_stopping = true;
            self.detector.cut();
            if self.regulators.all(|regulator| regulator.loose().is_none()) {
                // Legs that have not moved yet need no soft end.
                self.duties = Legs::both(Duty::OFF);
            }
            let Legs { one, two } = self.speeds();
            let speed: u32 = one.max(two).get().saturating_cast();
            self.stop = match urgency {
                Urgency::Quick => ARRIVE,
                Urgency::Soft => ARRIVE.max(Span::from_micros(STOP.saturating_mul(speed))),
            };
        }
    }

    /// Get whether motors and supply bear the speed.
    fn strain(&self, profile: &Profile, now: Moment, reading: &Reading, idle: Level) -> Strain {
        let reserve = &profile.reserve;
        let duty = self.duties.one.max(self.duties.two);
        let current = reading.currents.one.max(reading.currents.two);
        let combined = reading.currents.one.get().saturating_add(reading.currents.two.get());
        let dip = Level::new(idle.get().saturating_sub(reading.supply.get()));
        let is_rising = !self.is_steady();
        let limits = |value: Level, [loaded, excess]: [Level; 2]| match value {
            _ if !is_rising => Strain::None,
            _ if value > excess => Strain::Excess,
            _ if value > loaded => Strain::Loaded,
            _ => Strain::None,
        };
        let [full, excess] = reserve.duty;
        let is_soft = now.since(self.since) < profile.duties.soft;
        let by_duty = match duty {
            _ if duty >= excess => Strain::Excess,
            // At the lower limit of the start a weak leg cannot follow, either.
            _ if duty >= full && now.since(self.since) < reserve.early || is_soft && duty >= profile.duties.start => {
                Strain::Full
            },
            _ => Strain::None,
        };
        let by_rating = if is_rising && current > reserve.rated { Strain::Full } else { Strain::None };
        let by_supply = if Level::new(combined) > reserve.combined { limits(dip, reserve.dip) } else { Strain::None };
        let by_steady = if !is_rising && dip > reserve.steady { Strain::Excess } else { Strain::None };
        // The worst one counts.
        let worst = by_duty.min(limits(current, reserve.current)).min(by_rating).min(by_supply).min(by_steady);
        let has_spare = |value: Level, [limit, _]: [Level; 2]| value <= limit;
        if worst == Strain::None && duty < full && has_spare(current, reserve.current) && has_spare(dip, reserve.dip) {
            Strain::Spare
        } else {
            worst
        }
    }

    /// Add the start of this movement to `lessons`.
    pub fn teach(&self, profile: &Profile, lessons: &mut Lessons, end: End) {
        self.detector.teach(&profile.obstacle, lessons, end);
    }

    /// Get the legs that wait for the other one, which may need long for its
    /// duty or have dead sensors, on the short ways that free the desk.
    fn waits(&self, profile: &Profile, positions: Legs<Steps>) -> Legs<bool> {
        if !matches!(self.route.goal, Goal::Escape | Goal::Retreat | Goal::Return(_)) {
            return Legs::both(false);
        }
        let ways = self.ways(positions);
        let most = profile.homing.proof.saturating_mul(2);
        let is_ahead = |(own, other): (u32, u32), (place, behind): (Steps, Steps)| {
            own > other.saturating_add(most) || behind.way(self.route.direction, place) > profile.guard.crooked
        };
        let Legs { one, two } = positions;
        Legs { one: is_ahead((ways.one, ways.two), (one, two)), two: is_ahead((ways.two, ways.one), (two, one)) }
    }

    /// Get the way of each leg since the start.
    pub fn ways(&self, positions: Legs<Steps>) -> Legs<u32> {
        self.landings.zip(positions).map(|(landing, position)| landing.start.apart(position))
    }
}
