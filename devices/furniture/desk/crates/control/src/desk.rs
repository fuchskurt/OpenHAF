//! What the desk does: movements, the search for the reference, and the
//! conditions for both.

use crate::{
    budget::{Allowance, Budget, Recent},
    guard::{Purpose, permit::Permit},
    obstacle::{
        course::Course,
        observer::Normal,
        start::{End, Habits, Kind, Lessons},
    },
    profile::Profile,
    run::{Goal, Progress, Route, Run, Urgency},
    sensors::{Frame, Mean, Reading, Sensors},
    speed::Model,
    stage::{Output, Stage},
};
use deskshift_model::{
    command::{Command, Direction, LEASE, Movement, Ticket},
    fault::Fault,
    legs::{Leg, Legs},
    observation::{Activity, Diagnosis, Extremes, Lifetime, Outcome, Readings, Refusal, Status},
    settings::{Lock, Settings},
    time::{Moment, Span},
    units::{Duty, Height, Level, Speed, Steps, Temperature},
};

/// Longest time from a command to the start of the motors.
const PATIENCE: Span = Span::from_millis(1_500);

/// Time without a movement after which a position is final.
const STILL: Span = Span::from_millis(100);

/// Time without a use after which the sensors turn off.
const AWAKE: Span = Span::from_secs(10);

/// Time at rest after which the supply has its idle voltage.
const RECOVERY: Span = Span::from_millis(500);

/// Distance in steps at which the desk is at a height, 1.9 mm.
const NEAR: u32 = 30;

/// Position in steps below any reference.
const DEPTH: Steps = Steps::new(-30_000);

/// Steps by which a resting leg has to move until its position is stored again.
const DRIFT: u32 = 4;

/// What the desk needs to know besides its measurements.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Facts {
    /// Latched fault of the guard.
    pub fault:  Option<Fault>,
    /// Permission of the guard.
    pub permit: Option<Permit>,
    /// Number of the last [`Note`] that the flash holds.
    pub stored: u32,
}

/// What the desk has learned from its ways, for the flash.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Experience {
    /// What free starts downwards and upwards look like.
    pub habits:  Habits,
    /// Duties that the legs need downwards and upwards.
    pub models:  [Legs<Model>; 2],
    /// Loads at the start of free ways downwards and upwards.
    pub normals: [Normal; 2],
    /// How far the legs run on downwards and upwards, more than usual.
    pub runs:    [Legs<i32>; 2],
}

/// What the flash has to hold.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Note {
    /// Whether the motors stay off until a note with another number is stored.
    pub is_resting: bool,
    /// Counts over the life of the desk.
    pub lifetime:   Lifetime,
    /// Number, which changes with each note.
    pub number:     u32,
    /// Positions, `None` while they are not final.
    pub place:      Option<Legs<Steps>>,
    /// Time of the motors in the last 20 minutes.
    pub recent:     Recent,
}

/// Where the lower ends of the legs should be.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Floor {
    /// Steps since the start at the lower ends.
    ends:    Legs<Steps>,
    /// Whether the position was right, and not lost by a fault.
    is_sure: bool,
}

/// Movement that waits for its start.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Job {
    /// Way.
    route:  Route,
    /// Time of the command.
    since:  Moment,
    /// Number, `None` for a movement of the desk itself.
    ticket: Option<Ticket>,
}

/// State of the desk.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
#[expect(clippy::large_enum_variant, reason = "there is one state at a time")]
enum State {
    /// The motors are on.
    Moving(Run, Option<Ticket>),
    /// Nothing to do.
    #[default]
    Resting,
    /// Both legs are at their lower ends since this time.
    Settling(Moment, Option<Ticket>),
    /// A movement is about to start.
    Waiting(Job),
}

/// Desk with its measurements and its state.
#[derive(Clone, PartialEq, Eq, Debug)]
#[expect(clippy::struct_excessive_bools, reason = "each one is a condition of its own")]
pub struct Desk {
    /// Time of the last use.
    active:        Moment,
    /// Number of the last movement to a height or by a way.
    aimed:         Option<Ticket>,
    /// Time of the motors.
    budget:        Budget,
    /// Fault that the desk has found itself.
    complaint:     Option<Fault>,
    /// What free ways downwards and upwards look like.
    courses:       [Course; 2],
    /// Steps since the start from which the desk has come down, `None` once it
    /// has gone up again.
    descent:       Option<Steps>,
    /// How a movement ends that slows down.
    ending:        Outcome,
    /// Extremes since the start.
    extremes:      Extremes,
    /// Where the lower ends of the legs should be, for the next search.
    floor:         Option<Floor>,
    /// What free starts look like, for the flash.
    habits:        Habits,
    /// Whether the positions count from the reference.
    has_reference: bool,
    /// Last reading of the thermistor and its temperature.
    heat:          (Level, Temperature),
    /// Leg that has stood and not shown yet that its sensors work.
    held:          Option<Leg>,
    /// Supply at rest.
    idle:          Mean<10>,
    /// Whether a strain has slowed down the last movement.
    is_slowed:     bool,
    /// Whether the line of the thermistor gives no temperature.
    is_unmeasured: bool,
    /// Whether the temperature is too high to lift.
    is_warm:       bool,
    /// Since when the supply is good, after it was too low to lift.
    is_weak:       Option<Moment>,
    /// Way whose end is not known yet.
    landing:       Option<Route>,
    /// Outcome of the last movement.
    last:          Option<(Ticket, Outcome)>,
    /// Free starts downwards and upwards.
    lessons:       [Lessons; 2],
    /// Counts over the life of the desk.
    lifetime:      Lifetime,
    /// Lowest supply while the motors were on.
    lowest:        Option<Level>,
    /// Relations of speed and duty downwards and upwards.
    models:        [Legs<Model>; 2],
    /// Movement that follows the running one.
    next:          Option<Job>,
    /// Loads at the start of the last free ways downwards and upwards.
    normals:       [Normal; 2],
    /// Note for the flash.
    note:          Note,
    /// Outputs.
    output:        Output,
    /// Highest currents.
    peaks:         Legs<Level>,
    /// Values of the desk.
    profile:       &'static Profile,
    /// Ways of the legs during the search for the reference.
    proof:         Legs<u32>,
    /// Duties that have moved the legs downwards and upwards.
    pushes:        [Legs<Duty>; 2],
    /// Last measurements.
    reading:       Reading,
    /// Time of the last renewal.
    renewed:       Moment,
    /// How far the legs run on downwards and upwards, more than usual.
    runs:          [Legs<i32>; 2],
    /// Time of the last frame.
    seen:          Moment,
    /// Filters.
    sensors:       Sensors,
    /// Settings.
    settings:      Settings,
    /// Difference of the counted ways of both legs on a level desk.
    skew:          i32,
    /// Sequence of the outputs.
    stage:         Stage,
    /// State.
    state:         State,
    /// Positions of the resting legs and the time since when.
    still:         (Legs<Steps>, Moment),
    /// Time at which the motors were on for the last time.
    stopped:       Moment,
    /// Mean position of the last count of the way.
    walked:        Steps,
    /// Time of the motors since the last count.
    worked:        Span,
}

impl Desk {
    /// Begin a `job`, or let it follow the running movement.
    #[optimize(size)]
    fn accept(&mut self, now: Moment, job: Job) {
        self.renewed = now;
        self.is_slowed = false;
        self.landing = None;
        let positions = self.reading.positions;
        if let State::Moving(ref mut run, ref mut ticket) = self.state
            && run.route().goal == Goal::Travel
            && job.route.goal == Goal::Travel
            && run.route().direction == job.route.direction
            && run.redirect(self.profile, positions, job.route.target)
        {
            *ticket = job.ticket;
        } else if matches!(self.state, State::Moving(..) | State::Settling(..)) {
            self.stop(Outcome::Stopped, Urgency::Soft);
            if self.state == State::Resting {
                self.state = State::Waiting(job);
            } else {
                self.next = Some(job);
            }
        } else {
            self.state = State::Waiting(job);
        }
        self.last = job.ticket.map(|ticket| (ticket, Outcome::Running));
    }

    /// Go on with the running movement, and get the duties.
    fn advance(&mut self, now: Moment) -> Option<(Direction, Legs<Duty>)> {
        let idle = self.idle_supply();
        let State::Moving(ref mut run, owner) = self.state else { return None };
        let route = run.route();
        if route.goal.is_search() && now.since(run.since()) >= self.profile.homing.time {
            self.complaint = Some(Fault::HomingTime);
            return None;
        }
        let is_stopping = run.is_stopping();
        let [ref lower, ref upper] = self.courses;
        let course = if route.direction == Direction::Down { lower } else { upper };
        let progress = run.step(self.profile, now, &self.reading, idle, self.settings.sensitivity, course);
        let ways = run.ways(self.reading.positions);
        self.is_slowed |= run.is_strained();
        if route.goal == Goal::Retreat
            && let Some(leg) = self.held
        {
            let is_ahead = own(leg.other(), ways) >= self.profile.homing.proof.saturating_mul(2);
            if own(leg, ways) > self.profile.guard.still {
                // Its sensors work, and something was in its way.
                self.held = None;
            } else if route.direction == Direction::Down && is_ahead {
                // A leg needs little duty to sink, so its sensors are dead. A
                // lift may need long, and the guard notices it.
                self.complaint = Some(Fault::Stall(leg));
                return None;
            } else {
                // The other leg waits.
            }
        }
        match progress {
            Progress::Drive(duties) => return Some((route.direction, duties)),
            Progress::Stopped => self.finish(now, self.ending),
            // A search that has to stop does not go on with its next part.
            Progress::End if is_stopping && route.goal.is_search() => self.finish(now, self.ending),
            Progress::Held(_) | Progress::Obstacle => {
                self.held = if let Progress::Held(leg) = progress { Some(leg) } else { None };
                self.lifetime.obstacles = self.lifetime.obstacles.saturating_add(1);
                // The desk does not turn round after a stop or a lock.
                let is_final = self.next.is_none() && matches!(self.ending, Outcome::Stopped | Outcome::Withdrawn(_));
                self.finish(now, Outcome::Obstacle);
                if matches!(route.goal, Goal::Descend | Goal::Travel) && !(is_stopping && is_final) {
                    self.retreat(now, route.direction.opposite(), ways.one.min(ways.two));
                }
                if route.goal == Goal::Descend {
                    // It may have been the lower end, and the position wrong.
                    self.has_reference = false;
                }
            },
            Progress::End => match route.goal {
                // The desk went only a part of the way that the user wants.
                Goal::Escape => self.finish(now, Outcome::Withdrawn(Refusal::NoReference)),
                Goal::Return(refusal) => self.finish(now, Outcome::Withdrawn(refusal)),
                Goal::Retreat | Goal::Travel => self.finish(now, Outcome::Arrived),
                Goal::Descend => {
                    self.state = State::Waiting(Job { route: self.rise(), since: now, ticket: owner });
                },
                Goal::Rise => {
                    self.proof = ways;
                    let next = Route { direction: Direction::Down, goal: Goal::Land, target: DEPTH };
                    self.state = State::Waiting(Job { route: next, since: now, ticket: owner });
                },
                Goal::Land => {
                    let seen = self.proof.zip(ways).map(|(before, after)| before.max(after));
                    if let Some(leg) = seen.find(|&way| way < self.profile.homing.proof) {
                        // Sensors that never change look like a leg at its end.
                        self.complaint = Some(Fault::Stall(leg));
                    } else if self.is_held(ways) {
                        self.lifetime.obstacles = self.lifetime.obstacles.saturating_add(1);
                        self.finish(now, Outcome::Obstacle);
                        self.retreat(now, Direction::Up, ways.one.min(ways.two));
                    } else {
                        self.state = State::Settling(now, owner);
                    }
                },
                Goal::Raise => {
                    self.has_reference = true;
                    self.lifetime.homings = self.lifetime.homings.saturating_add(1);
                    self.finish(now, Outcome::Arrived);
                },
            },
        }
        None
    }

    /// Get the height to which the desk is on its way, `None` for the end of
    /// the travel.
    fn aim(&self) -> Option<Steps> {
        let (route, ticket) = match (self.next, &self.state) {
            (Some(job), _) | (None, &State::Waiting(job)) => (job.route, job.ticket),
            (None, &State::Moving(ref run, ticket)) if !run.is_stopping() => (run.route(), ticket),
            (None, &(State::Moving(..) | State::Resting | State::Settling(..))) => return None,
        };
        (route.goal == Goal::Travel && ticket.is_some() && ticket == self.aimed).then_some(route.target)
    }

    /// Stop the desk when it gets too hot. The way back from an obstacle and
    /// the search go on.
    fn check_heat(&mut self) {
        let [hot, cool] = self.profile.heat;
        let (_, temperature) = self.heat;
        let was_warm = self.is_warm;
        self.is_warm = temperature >= hot || self.is_warm && temperature > cool;
        // An open line of the thermistor does not show the heat.
        self.is_unmeasured = !self.profile.gauges.temperature.knows(self.reading.temperature);
        // A movement down that waits for the end of the stop stays.
        let State::Moving(ref run, _) = self.state else { return };
        if run.route().goal != Goal::Travel || run.is_stopping() {
            return;
        }
        let is_lifting = run.route().direction == Direction::Up;
        let reason = match is_lifting {
            _ if self.is_warm && !was_warm => Refusal::Hot,
            true if self.is_hot() => Refusal::Hot,
            true if self.is_unmeasured => Refusal::NotReady,
            true | false => return,
        };
        self.stop(Outcome::Withdrawn(reason), Urgency::Soft);
    }

    /// Stop a movement that is not renewed.
    fn check_lease(&mut self, now: Moment) {
        if self.ticket().is_some() && now.since(self.renewed) >= LEASE {
            self.stop(Outcome::Expired, Urgency::Soft);
        }
    }

    /// Check whether the motors may lift, if the `route` needs that.
    fn check_lift(&self, route: Route) -> Result<(), Refusal> {
        if route.direction == Direction::Down || route.goal.is_homing() { Ok(()) } else { self.check_strength() }
    }

    /// Check whether motors and supply may lift.
    fn check_strength(&self) -> Result<(), Refusal> {
        if self.is_hot() {
            Err(Refusal::Hot)
        } else if self.is_weak.is_some() {
            Err(Refusal::Supply)
        } else if self.is_unmeasured {
            Err(Refusal::NotReady)
        } else {
            Ok(())
        }
    }

    /// Stop the desk when the supply gets too low.
    fn check_supply(&mut self, now: Moment) {
        let values = &self.profile.supply;
        let supply = self.reading.supply;
        let is_resting = self.stage.is_resting();
        if is_resting {
            // The time counts only while the supply stays good.
            self.is_weak = match self.is_weak {
                Some(_) if supply < values.good => Some(now),
                weak => weak.filter(|&since| now.since(since) < values.rest),
            };
            if now.since(self.stopped) >= RECOVERY && supply >= values.good {
                self.idle.add(supply);
            }
            return;
        }
        if supply >= values.lowest {
            return;
        }
        // The outputs still change for a moment after a movement, which may be
        // followed by a retreat or the next part of the search.
        let is_running = matches!(self.state, State::Moving(ref run, _) if now.since(run.since()) >= values.onset);
        if is_running {
            self.is_weak = Some(now);
            self.finish(now, Outcome::Withdrawn(Refusal::Supply));
        }
    }

    /// Note the outcome of the movement if it still is the last one.
    fn close(&mut self, outcome: Outcome) {
        if let Some(ticket) = self.own_ticket()
            && let Some((last, ref mut noted)) = self.last
            && last == ticket
        {
            *noted = outcome;
        }
    }

    /// Take a `command`.
    #[inline]
    #[optimize(size)]
    pub fn command(&mut self, now: Moment, command: Command, fault: Option<Fault>) {
        self.refresh(now);
        if !matches!(command, Command::Configure(_) | Command::Renew(_)) {
            self.active = now;
        }
        match command {
            Command::Acknowledge => {
                self.stop(Outcome::Stopped, Urgency::Quick);
                self.complaint = None;
                // The jumps of the Hall sensors count from here on.
                self.sensors.set(self.reading.positions);
            },
            Command::Configure(settings) => self.set(settings),
            Command::ForgetLessons => self.forget(),
            Command::ForgetTime => self.budget = Budget::new(now, Recent::default()),
            Command::Renew(ticket) => {
                if self.ticket() == Some(ticket) {
                    self.renewed = now;
                }
            },
            Command::Start(ticket, movement) => {
                let started = self.prepare(now, ticket, movement, fault);
                match started {
                    Ok(job) => {
                        self.accept(now, job);
                        self.aimed = matches!(movement, Movement::Go(_) | Movement::Shift(_)).then_some(ticket);
                    },
                    Err(refusal) => {
                        // The old movement does not go on behind a refused one.
                        self.stop(Outcome::Stopped, Urgency::Soft);
                        self.last = Some((ticket, Outcome::Refused(refusal)));
                    },
                }
            },
            // The task of the desk leaves it.
            Command::Restart | Command::Stop => self.stop(Outcome::Stopped, Urgency::Quick),
            Command::Wipe => self.wipe(now),
        }
    }

    /// End everything because of a `fault` that is found outside.
    #[inline]
    pub fn complain(&mut self, now: Moment, fault: Fault) {
        self.complaint = self.complaint.or(Some(fault));
        self.fail(now, fault);
        self.output = self.stage.cut(now);
    }

    /// Get the fault that the desk has found itself.
    #[inline]
    #[must_use = "the guard has to latch it"]
    pub const fn complaint(&self) -> Option<Fault> { self.complaint }

    /// Learn how far the legs run on, from where they rest after a way.
    fn correct(&mut self, positions: Legs<Steps>) {
        let Some(Route { direction, goal: _, target }) = self.landing.take() else { return };
        let most: i32 = self.profile.pacing.margin.saturating_cast();
        let [ref mut falls, ref mut rises] = self.runs;
        let runs = if direction == Direction::Down { falls } else { rises };
        *runs = runs.zip(positions).map(|(run, position)| {
            let over: i32 = target.way(direction, position).saturating_cast();
            let under: i32 = position.way(direction, target).saturating_cast();
            let off = over.saturating_sub(under);
            // Half of it, so that one way does not count too much. A motor
            // that stops slowly needs more than one that stops at once.
            let next = run.saturating_add(off.saturating_add(off.signum()).div_euclid(2));
            next.clamp(most.saturating_neg(), most.saturating_mul(2))
        });
    }

    /// Add the way and the time of the motors since the last count.
    fn count_way(&mut self, positions: Legs<Steps>) {
        let place = middle(positions);
        let scale: u32 = self.profile.scale.steps.saturating_cast();
        let way = place.apart(self.walked).saturating_mul(10).checked_div(scale).unwrap_or(0);
        self.lifetime.distance = self.lifetime.distance.saturating_add(way);
        self.walked = place;
        let micros = self.worked.micros();
        self.lifetime.worked = self.lifetime.worked.saturating_add(micros.div_euclid(1_000_000));
        // The rest counts next time.
        self.worked = Span::from_micros(micros.rem_euclid(1_000_000));
    }

    /// Get the highest speed on the way of a `route`.
    fn cruise(&self, route: Route) -> Speed {
        let share = i32::from(self.settings.speed.get());
        let limit = match (route.direction, route.goal) {
            // The way back from an obstacle frees what is under pressure.
            (Direction::Down, Goal::Retreat) => share,
            (Direction::Down, _) => share.min(self.settings.descent.get().into()),
            (Direction::Up, _) if self.budget.allowance(&self.profile.budget) != Allowance::Full => {
                share.min(self.profile.slow.into())
            },
            (Direction::Up, _) => share,
        };
        let speed = Speed::new(self.profile.pacing.cruise.get().saturating_mul(limit).div_euclid(100));
        match route.goal {
            Goal::Descend => speed.max(self.profile.homing.speed),
            Goal::Escape => self.profile.homing.speed,
            Goal::Land | Goal::Raise | Goal::Retreat | Goal::Return(_) | Goal::Rise | Goal::Travel => speed,
        }
    }

    /// Get the measurements for a diagnosis.
    #[inline]
    #[must_use = "the measurements are only read"]
    #[optimize(size)]
    pub fn diagnosis(&self, now: Moment) -> Diagnosis {
        let speeds = if let State::Moving(ref run, _) = self.state { run.speeds() } else { Legs::default() };
        let Reading {
            blind: _,
            currents,
            is_ready: _,
            positions,
            pressures,
            skips: _,
            supply,
            temperature,
            travelled: _,
        } = self.reading;
        // The supply of a running converter is never 0.
        let is_known = supply != Level::default();
        Diagnosis {
            at: now,
            duties: if let Output::Drive(_, duties) = self.output { duties } else { Legs::both(Duty::OFF) },
            positions,
            readings: is_known.then(|| Readings {
                currents: self.profile.gauges.milliamperes(currents),
                pressures,
                supply: self.profile.gauges.millivolts(supply),
                temperature: self.profile.gauges.temperature.value(temperature),
            }),
            speeds,
            wait: self.waiting(now),
            worked: self.budget.used().micros().div_euclid(1_000_000).saturating_cast(),
        }
    }

    /// Lift a desk without a reference by up to `way` steps: what it presses on
    /// has to get free before the search.
    #[optimize(size)]
    fn escape(&self, now: Moment, ticket: Ticket, way: u32) -> Result<Job, Refusal> {
        let most = match self.check_strength() {
            Ok(()) => self.profile.back_off,
            Err(refusal) => self.way_back().ok_or(refusal)?,
        };
        if way <= NEAR {
            return Err(Refusal::AtTarget);
        }
        let target = middle(self.reading.positions).onward(Direction::Up, way.min(most));
        let route = Route { direction: Direction::Up, goal: Goal::Escape, target };
        Ok(Job { route, since: now, ticket: Some(ticket) })
    }

    /// Get what the desk has learned, for the flash.
    #[inline]
    #[must_use = "the flash has to hold it"]
    pub const fn experience(&self) -> Experience {
        Experience { habits: self.habits, models: self.models, normals: self.normals, runs: self.runs }
    }

    /// Get the extremes since the start.
    #[inline]
    #[must_use = "the extremes are only read"]
    #[optimize(size)]
    pub fn extremes(&self) -> Extremes {
        let gauges = &self.profile.gauges;
        Extremes {
            currents: gauges.milliamperes(self.peaks),
            supply: self.lowest.map(|supply| gauges.millivolts(supply)),
            ..self.extremes
        }
    }

    /// End everything because of a `fault`.
    fn fail(&mut self, now: Moment, fault: Fault) {
        if self.state != State::Resting {
            self.lifetime.faults = self.lifetime.faults.saturating_add(1);
            self.finish(now, Outcome::Failed);
        }
        if fault.spoils_position() {
            // What stops the next search far from the last known end is not
            // this end.
            self.lose_reference(false);
        }
    }

    /// End the running movement at once.
    #[optimize(size)]
    fn finish(&mut self, now: Moment, outcome: Outcome) {
        self.close(outcome);
        // A soft stop has begun because of a reason to lift no more, if any.
        let was_stopping = matches!(self.state, State::Moving(ref run, _) if run.is_stopping());
        if let State::Moving(ref run, _) = self.state {
            let end = if matches!(outcome, Outcome::Failed | Outcome::Obstacle) { End::Blocked } else { End::Free };
            let is_down = run.route().direction == Direction::Down;
            let [ref mut down, ref mut up] = self.lessons;
            let lessons = if is_down { down } else { up };
            let [ref mut sinking, ref mut rising] = self.courses;
            let [ref mut falling, ref mut lifting] = self.normals;
            let normal = if is_down { falling } else { lifting };
            run.learn(if is_down { sinking } else { rising }, normal, end);
            self.landing = (outcome == Outcome::Arrived && run.route().goal == Goal::Travel).then(|| run.route());
            run.teach(self.profile, lessons, end);
            let [ref mut descending, ref mut ascending] = self.models;
            let models = if is_down { descending } else { ascending };
            if run.is_forced() {
                // The load may be another one.
                *models = Legs::default();
            }
            if outcome == Outcome::Arrived && run.route().goal == Goal::Travel {
                run.show(models);
            }
            let [ref mut below, ref mut above] = self.pushes;
            let push = if is_down { below } else { above };
            let [ref mut lower, ref mut upper] = self.habits;
            let habit = if is_down { lower } else { upper };
            match (end, run.route().goal) {
                (End::Blocked, _) => {
                    *habit = habit.filter(|known| lessons.knows(&self.profile.obstacle, known));
                },
                (End::Free, Goal::Travel) => {
                    *push = run.loose().unwrap_or(*push);
                    *habit = lessons.habit(&self.profile.obstacle, *push).or(*habit);
                },
                // The search has a force of its own, and a retreat follows an
                // obstacle.
                (
                    End::Free,
                    Goal::Descend
                    | Goal::Escape
                    | Goal::Land
                    | Goal::Raise
                    | Goal::Retreat
                    | Goal::Return(_)
                    | Goal::Rise,
                ) => {},
            }
        }
        self.still = (self.reading.positions, now);
        self.output = self.stage.cut(now);
        self.state = match self.next.take() {
            // It was asked for after the reason of a soft stop.
            Some(job)
                if matches!(outcome, Outcome::Arrived | Outcome::Expired | Outcome::Stopped)
                    || was_stopping && matches!(outcome, Outcome::Withdrawn(Refusal::Hot | Refusal::NotReady)) =>
            {
                State::Waiting(Job { since: now, ..job })
            },
            Some(job) => {
                self.last = job.ticket.map(|ticket| (ticket, outcome));
                State::Resting
            },
            None => State::Resting,
        };
    }

    /// Forget all that the desk has learned.
    #[optimize(size)]
    fn forget(&mut self) {
        self.courses = Default::default();
        self.habits = [None; 2];
        self.landing = None;
        self.lessons = Default::default();
        self.models = Default::default();
        self.normals = Default::default();
        self.pushes = Default::default();
        self.runs = Default::default();
    }

    /// Get the height, `None` without a reference.
    #[inline]
    #[must_use = "the height is only read"]
    pub fn height(&self) -> Option<Height> {
        self.has_reference.then(|| self.profile.scale.height(self.reading.positions))
    }

    /// Get the supply at rest.
    fn idle_supply(&self) -> Level {
        let level = self.idle.get();
        if level == Level::default() { self.profile.supply.idle } else { level }
    }

    /// Whether something holds the legs above their lower ends, after a part
    /// of the search with these `ways`. The next search takes any end.
    fn is_held(&mut self, ways: Legs<u32>) -> bool {
        let limits = &self.profile.guard;
        let floor = self.floor.take();
        let travelled = self.reading.travelled;
        let is_far = floor.is_some_and(|Floor { ends, is_sure }| {
            // Something below one leg would become a tilt that nobody notices.
            let tilt = ends.difference().abs_diff(travelled.difference());
            is_sure && tilt > self.profile.homing.proof
                || ends.zip(travelled).find(|&(end, place)| end.apart(place) > limits.crooked).is_some()
        });
        // The legs sink at least as far as they have risen.
        let is_short = |(risen, sunk): (u32, u32)| sunk.saturating_add(limits.reverse) < risen;
        is_far || self.proof.zip(ways).find(|&pair| is_short(pair)).is_some()
    }

    /// Whether the motors or the desk are too hot to lift.
    fn is_hot(&self) -> bool { self.is_warm || self.budget.allowance(&self.profile.budget) == Allowance::Spent }

    /// Whether all outputs to the motors are low.
    #[inline]
    #[must_use = "the outputs are only read"]
    pub const fn is_quiet(&self) -> bool { self.stage.is_resting() }

    /// Whether no movement runs or waits.
    #[inline]
    #[must_use = "the state is only read"]
    pub fn is_resting(&self) -> bool { self.state == State::Resting && self.stage.is_resting() }

    /// Whether the sensors may turn off.
    #[inline]
    #[must_use = "the sensors follow it"]
    pub fn is_unused(&self, now: Moment) -> bool {
        self.is_resting()
            && self.note.is_resting
            // Only a frame can tell that the desk is cool again.
            && !self.is_warm
            // The time at a good supply only counts while it is measured.
            && self.is_weak.is_none()
            && now.since(self.active) >= AWAKE
    }

    /// Get the free starts in `direction`.
    const fn lessons(&self, direction: Direction) -> &Lessons {
        let [ref down, ref up] = self.lessons;
        match direction {
            Direction::Down => down,
            Direction::Up => up,
        }
    }

    /// Get the counts over the life of the desk.
    #[inline]
    #[must_use = "the counts are only read"]
    pub const fn lifetime(&self) -> Lifetime { self.lifetime }

    /// Forget the reference, but not where the lower ends should be.
    #[optimize(size)]
    fn lose_reference(&mut self, is_sure: bool) {
        if self.has_reference {
            self.has_reference = false;
            let known = self.reading.travelled.zip(self.reading.positions);
            let ends = known.map(|(steps, place)| Steps::new(steps.get().saturating_sub(place.get())));
            self.floor = Some(Floor { ends, is_sure });
        } else {
            self.floor = self.floor.map(|floor| Floor { is_sure: floor.is_sure && is_sure, ..floor });
        }
    }

    /// Count times, ways and extremes.
    fn measure(&mut self, now: Moment) {
        let is_on = self.refresh(now);
        if is_on {
            self.worked = self.worked.saturating_add(now.since(self.seen));
        }
        self.seen = now;
        let Reading {
            blind: _,
            currents,
            is_ready: _,
            positions,
            pressures: _,
            skips: _,
            supply,
            temperature,
            travelled: _,
        } = self.reading;
        // A temperature rarely changes, and its value takes some divisions.
        if self.heat.0 != temperature {
            self.heat = (temperature, self.profile.gauges.temperature.value(temperature));
            self.extremes.temperature = self.extremes.temperature.max(self.heat.1);
        }
        if is_on {
            self.peaks = self.peaks.zip(currents).map(|(peak, current)| peak.max(current));
            self.lowest = Some(self.lowest.map_or(supply, |lowest| lowest.min(supply)));
            if self.has_reference {
                let apart: u16 = positions.one.apart(positions.two).saturating_cast();
                self.extremes.crooked = self.extremes.crooked.max(apart);
            }
        }
    }

    /// Create a desk with the stored `note` and `experience`.
    #[inline]
    #[must_use = "the desk is only made"]
    #[optimize(size)]
    pub fn new(
        profile: &'static Profile,
        now: Moment,
        settings: Settings,
        note: &Note,
        experience: Experience,
    ) -> Self {
        let Experience { habits, models, normals, runs } = experience;
        let Note { is_resting: _, lifetime, number: _, place, recent } = *note;
        let known = place.filter(|positions| is_possible(profile, *positions));
        let positions = known.unwrap_or_default();
        let mut sensors = Sensors::default();
        sensors.set(positions);
        Self {
            active: now,
            aimed: None,
            budget: Budget::new(now, recent),
            complaint: None,
            courses: Default::default(),
            descent: None,
            ending: Outcome::Stopped,
            extremes: Extremes::default(),
            floor: None,
            habits,
            has_reference: known.is_some(),
            heat: (Level::default(), Temperature::default()),
            held: None,
            idle: Mean::default(),
            is_slowed: false,
            is_unmeasured: false,
            is_warm: false,
            is_weak: None,
            landing: None,
            last: None,
            lifetime,
            lessons: habits.map(Lessons::new),
            lowest: None,
            models,
            next: None,
            normals,
            output: Output::Rest,
            note: Note { is_resting: true, lifetime, number: 0, place: known, recent },
            peaks: Legs::default(),
            profile,
            proof: Legs::default(),
            pushes: habits.map(|habit| habit.map_or_else(Legs::default, |start| start.push)),
            reading: Reading { positions, ..Reading::default() },
            renewed: now,
            runs,
            sensors,
            settings,
            skew: 0,
            stage: Stage::default(),
            state: State::Resting,
            still: (positions, now),
            stopped: now,
            walked: middle(positions),
            worked: Span::ZERO,
            seen: now,
        }
    }

    /// Get the note for the flash.
    #[inline]
    #[must_use = "the note has to be stored"]
    pub const fn note(&self) -> Note { self.note }

    /// Note that the motors may start, without a position.
    fn note_movement(&mut self) {
        let number = self.note.number.wrapping_add(1);
        self.note =
            Note { is_resting: false, lifetime: self.lifetime, number, place: None, recent: self.budget.recent() };
    }

    /// Note that the desk rests, at this `place` if it is known.
    fn note_rest(&mut self, place: Option<Legs<Steps>>) {
        let number = self.note.number.wrapping_add(1);
        self.note = Note { is_resting: true, lifetime: self.lifetime, number, place, recent: self.budget.recent() };
    }

    /// Get the number of the present movement.
    const fn own_ticket(&self) -> Option<Ticket> {
        match self.state {
            State::Waiting(ref job) => job.ticket,
            State::Moving(_, ticket) | State::Settling(_, ticket) => ticket,
            State::Resting => None,
        }
    }

    /// Forget all measurements but the positions, before the sensors are off.
    #[inline]
    pub fn pause(&mut self) {
        self.sensors.pause();
        let (positions, travelled) = (self.reading.positions, self.reading.travelled);
        self.reading = Reading { positions, travelled, ..Reading::default() };
    }

    /// Check a `movement`, and get its way.
    #[optimize(size)]
    fn prepare(&self, now: Moment, ticket: Ticket, movement: Movement, fault: Option<Fault>) -> Result<Job, Refusal> {
        if fault.or(self.complaint).is_some() {
            return Err(Refusal::Fault);
        }
        if self.settings.lock == Lock::Locked {
            return Err(Refusal::Locked);
        }
        let route = if movement == Movement::Home {
            // Above the lowest height by as much as a leg may be wrong.
            let target = self.profile.travel.lowest.onward(Direction::Up, self.profile.guard.crooked);
            let is_far = middle(self.reading.positions).way(Direction::Down, target) > NEAR;
            if self.has_reference && is_far {
                Route { direction: Direction::Down, goal: Goal::Descend, target }
            } else {
                self.rise()
            }
        } else {
            if !self.has_reference {
                let way = match movement {
                    Movement::Shift(way) => u32::from(way.unsigned_abs())
                        .saturating_mul(self.profile.scale.steps.saturating_cast())
                        .div_euclid(100),
                    Movement::Toward(_) => u32::MAX,
                    Movement::Go(_) | Movement::Home => 0,
                };
                let is_up = matches!(movement, Movement::Shift(1..) | Movement::Toward(Direction::Up));
                if !is_up {
                    return Err(Refusal::NoReference);
                }
                return self.escape(now, ticket, way);
            }
            let positions = self.reading.positions;
            let place = middle(positions);
            let [lowest, highest] = self.range();
            let toward = |height: Height| {
                let wish = self.profile.scale.position(height).min(highest).max(lowest);
                (if wish > place { Direction::Up } else { Direction::Down }, wish)
            };
            let (direction, target) = match movement {
                Movement::Toward(Direction::Down) => (Direction::Down, lowest),
                Movement::Toward(Direction::Up) => (Direction::Up, highest),
                Movement::Go(height) => toward(height),
                Movement::Home => return Err(Refusal::NoReference),
                Movement::Shift(way) if let Some(goal) = self.aim() => {
                    let height = self.profile.scale.height(Legs::both(goal)).get().saturating_add_signed(way);
                    toward(Height::from_tenths(height))
                },
                Movement::Shift(way) => {
                    let height = self.profile.scale.height(positions).get().saturating_add_signed(way);
                    let (_, target) = toward(Height::from_tenths(height));
                    // The range of the user does not turn the way round.
                    (if way < 0 { Direction::Down } else { Direction::Up }, target)
                },
            };
            // A moving desk runs on, and comes back to a height when it is at
            // rest.
            let is_passing = match movement {
                Movement::Go(_) | Movement::Home | Movement::Toward(_) => self.state != State::Resting,
                Movement::Shift(_) => self.aim().is_some(),
            };
            if place.way(direction, target) <= NEAR && !is_passing {
                return Err(Refusal::AtTarget);
            }
            Route { direction, goal: Goal::Travel, target }
        };
        let job = Job { route, since: now, ticket: Some(ticket) };
        self.check_lift(route).map(|()| job).or_else(|refusal| {
            let back = self.way_back().ok_or(refusal)?;
            let way = middle(self.reading.positions).way(Direction::Up, route.target).min(back);
            let target = middle(self.reading.positions).onward(Direction::Up, way);
            Ok(Job { route: Route { direction: Direction::Up, goal: Goal::Return(refusal), target }, ..job })
        })
    }

    /// Get the purpose of the movement for the guard.
    #[inline]
    #[must_use = "the guard needs it"]
    pub const fn purpose(&self) -> Purpose {
        let goal = match self.state {
            State::Moving(ref run, _) => run.route().goal,
            State::Waiting(ref job) => job.route.goal,
            State::Settling(..) => Goal::Raise,
            State::Resting => return if self.has_reference { Purpose::Travel } else { Purpose::Homing },
        };
        match goal {
            // The position may be wrong, so the end may come early.
            Goal::Descend | Goal::Land | Goal::Rise => Purpose::Landing,
            Goal::Retreat | Goal::Return(_) | Goal::Travel if self.has_reference => Purpose::Travel,
            Goal::Escape | Goal::Raise | Goal::Retreat | Goal::Return(_) | Goal::Travel => Purpose::Homing,
        }
    }

    /// Get the lowest and the highest position for the user.
    fn range(&self) -> [Steps; 2] {
        let travel = self.profile.travel;
        let limit = |height: Option<Height>, end: Steps| {
            height.map_or(end, |known| self.profile.scale.position(known).max(travel.lowest).min(travel.highest))
        };
        [limit(self.settings.lowest, travel.lowest), limit(self.settings.highest, travel.highest)]
    }

    /// Get the last measurements.
    #[inline]
    #[must_use = "the measurements are only read"]
    pub const fn reading(&self) -> &Reading { &self.reading }

    /// Bring the time of the motors up to date, also without a frame, and get
    /// whether a motor is on.
    #[inline]
    pub fn refresh(&mut self, now: Moment) -> bool {
        let is_on = self.output.driven().is_some();
        self.budget.update(now, is_on);
        // The times get older.
        if self.note.is_resting && self.state == State::Resting && self.note.recent != self.budget.recent() {
            self.note_rest(self.note.place);
        }
        is_on
    }

    /// Get the way of a movement from where the desk rests now. It may have
    /// run past the target of a movement that followed another one.
    fn renewed_route(&self, route: Route) -> Route {
        let is_above = route.target > middle(self.reading.positions);
        match route.goal {
            Goal::Travel => Route { direction: if is_above { Direction::Up } else { Direction::Down }, ..route },
            Goal::Descend | Goal::Escape | Goal::Land | Goal::Raise | Goal::Retreat | Goal::Return(_) | Goal::Rise => {
                route
            },
        }
    }

    /// Watch the resting legs until their positions are final.
    fn rest(&mut self, now: Moment) {
        if self.held.take().is_some() {
            // Its sensors may have missed steps.
            self.lose_reference(false);
        }
        let positions = self.reading.positions;
        let (seen, since) = self.still;
        if seen != positions {
            self.still = (positions, now);
            return;
        }
        if self.stage.is_resting() && now.since(since) >= STILL {
            self.has_reference &= is_possible(self.profile, positions);
            self.correct(positions);
            let place = self.has_reference.then_some(positions);
            // A leg that sinks needs a new note, but not for each step.
            let is_kept = match (self.note.place, place) {
                (Some(old), Some(new)) => old.zip(new).all(|&(before, after)| before.apart(after) < DRIFT),
                (None, None) => true,
                (None, Some(_)) | (Some(_), None) => false,
            };
            if !self.note.is_resting || !is_kept {
                if self.has_reference {
                    self.count_way(positions);
                }
                self.note_rest(place);
            }
        }
    }

    /// Back off from an obstacle, within the range of the user or by the way
    /// of `come` steps that has just been free.
    #[optimize(size)]
    fn retreat(&mut self, now: Moment, direction: Direction, come: u32) {
        if self.settings.lock == Lock::Locked {
            return;
        }
        let place = middle(self.reading.positions);
        let [lowest, highest] = self.range();
        let end = if direction == Direction::Up { highest } else { lowest };
        // Without a reference only the way back is known to be free.
        let room = if self.has_reference { place.way(direction, end).max(come) } else { come };
        let target = place.onward(direction, self.profile.back_off.min(room));
        if place.way(direction, target) > self.profile.pacing.margin {
            let route = Route { direction, goal: Goal::Retreat, target };
            self.state = State::Waiting(Job { route, since: now, ticket: None });
        }
    }

    /// Get the first part of the search, which lifts the legs a little.
    const fn rise(&self) -> Route {
        let target = Steps::REFERENCE.onward(Direction::Up, self.profile.homing.rise);
        Route { direction: Direction::Up, goal: Goal::Rise, target }
    }

    /// Take new settings. A lock stops the desk.
    #[inline]
    #[optimize(size)]
    pub fn set(&mut self, settings: Settings) {
        self.settings = settings;
        let way = if let State::Moving(ref run, _) = self.state { Some(run.route()) } else { None };
        let cruise = way.map(|known| self.cruise(known));
        if let State::Moving(ref mut run, _) = self.state
            && let Some(speed) = cruise
        {
            run.limit(self.profile, speed);
        }
        if settings.lock == Lock::Locked {
            self.stop(Outcome::Withdrawn(Refusal::Locked), Urgency::Quick);
        }
        let [lowest, highest] = self.range();
        let running = match self.state {
            State::Moving(ref run, _) => Some(run.route()),
            State::Waiting(ref job) => Some(job.route),
            State::Resting | State::Settling(..) => None,
        };
        let mut routes = running.into_iter().chain(self.next.map(|job| job.route));
        if routes.any(|route| route.goal == Goal::Travel && !(lowest..=highest).contains(&route.target)) {
            self.stop(Outcome::Stopped, Urgency::Soft);
        }
    }

    /// Get the settings.
    #[inline]
    #[must_use = "the settings are only read"]
    pub const fn settings(&self) -> Settings { self.settings }

    /// Set the reference after a rest at the lower ends.
    #[optimize(size)]
    fn settle(&mut self, now: Moment, since: Moment, ticket: Option<Ticket>) {
        if now.since(since) < self.profile.homing.settle {
            return;
        }
        let zero = Legs::both(Steps::REFERENCE);
        self.sensors.set(zero);
        self.reading.positions = zero;
        // Both legs are at their ends, so the desk is level.
        self.skew = self.reading.travelled.difference();
        self.walked = Steps::REFERENCE;
        // The legs stop `margin` before their target.
        let target = self.profile.travel.lowest.onward(Direction::Up, self.profile.pacing.margin);
        let route = Route { direction: Direction::Up, goal: Goal::Raise, target };
        self.state = State::Waiting(Job { route, since: now, ticket });
    }

    /// Get the state for the remote control.
    #[inline]
    #[must_use = "the state is only read"]
    pub fn status(&self, fault: Option<Fault>) -> Status {
        let route = match self.state {
            State::Moving(ref run, _) => Some(run.route()),
            State::Waiting(ref job) => Some(job.route),
            State::Resting | State::Settling(..) => None,
        };
        let activity = match route {
            Some(Route { direction, goal: Goal::Retreat | Goal::Return(_), target: _ }) => {
                Activity::BackingOff(direction)
            },
            Some(Route { direction, goal: Goal::Escape | Goal::Travel, target: _ }) => Activity::Moving(direction),
            None if self.state == State::Resting => Activity::Resting,
            None | Some(_) => Activity::Homing,
        };
        Status {
            activity,
            fault: fault.or(self.complaint),
            height: self.height(),
            is_hot: self.is_hot(),
            is_slowed: self.is_slowed,
            last: self.last,
        }
    }

    /// Take a `frame` and get the next outputs.
    #[inline]
    pub fn step(&mut self, now: Moment, frame: &Frame, facts: &Facts) -> Output {
        self.reading = self.sensors.take(&self.profile.hall, frame);
        self.measure(now);
        if self.has_reference {
            let (positions, travelled) = (self.reading.positions, self.reading.travelled);
            self.skew = travelled.difference().saturating_sub(positions.difference());
        }
        if let Some(fault) = facts.fault.or(self.complaint) {
            self.fail(now, fault);
        }
        self.check_lease(now);
        self.check_supply(now);
        self.check_heat();
        let wanted = match self.state {
            State::Resting => {
                self.rest(now);
                None
            },
            State::Settling(since, ticket) => {
                self.settle(now, since, ticket);
                None
            },
            State::Waiting(job) => {
                self.wait(now, job, facts);
                None
            },
            State::Moving(..) => self.advance(now),
        };
        self.output = match wanted {
            Some((direction, _)) if !facts.permit.is_some_and(|permit| permit.allows(now, direction)) => {
                // A valid permit without a way tells that the desk is at an
                // end.
                let is_fresh = facts.permit.is_some_and(|permit| permit.is_fresh(now));
                let reason = if is_fresh { Refusal::AtTarget } else { Refusal::NotReady };
                self.finish(now, Outcome::Withdrawn(reason));
                self.stage.cut(now)
            },
            _ => self.stage.step(now, wanted),
        };
        if !self.stage.is_resting() {
            self.stopped = now;
            self.active = now;
        }
        self.output
    }

    /// Slow down and stop, which ends with this `outcome`.
    #[optimize(size)]
    fn stop(&mut self, outcome: Outcome, urgency: Urgency) {
        if let Some(job) = self.next.take() {
            self.last = job.ticket.map(|ticket| (ticket, outcome));
        }
        match self.state {
            State::Moving(ref mut run, _) => {
                // A stop or a lock counts more than a lost renewal before it.
                if !run.is_stopping() || self.ending == Outcome::Expired {
                    self.ending = outcome;
                }
                run.stop(urgency);
            },
            State::Waiting(_) | State::Settling(..) => {
                self.close(outcome);
                self.state = State::Resting;
            },
            State::Resting => {},
        }
    }

    /// Get the number of the movement that needs a renewal: the last one asked
    /// for.
    const fn ticket(&self) -> Option<Ticket> {
        if let Some(ref job) = self.next { job.ticket } else { self.own_ticket() }
    }

    /// Start a waiting movement when everything is ready.
    #[optimize(size)]
    fn wait(&mut self, now: Moment, job: Job, facts: &Facts) {
        let Job { route: wish, since, ticket } = job;
        if wish.goal != Goal::Retreat && self.held.take().is_some() {
            self.lose_reference(false);
            if !wish.goal.is_homing() {
                return self.finish(now, Outcome::Refused(Refusal::NoReference));
            }
        }
        // The flash must not have a position while the desk moves. The last
        // note of the resting desk comes first, because it makes room for this
        // one.
        if self.note.is_resting && facts.stored == self.note.number {
            self.note_movement();
        }
        let is_stored = !self.note.is_resting && facts.stored == self.note.number;
        if wish.goal == Goal::Rise && self.has_reference {
            self.lose_reference(true);
        }
        let pause = if wish.goal == Goal::Retreat { self.profile.retreat } else { self.profile.pause };
        let is_free = self.stage.is_resting() && now.since(self.stopped) >= pause;
        let route = if is_free { self.renewed_route(wish) } else { wish };
        if route.goal == Goal::Travel && is_free {
            if middle(self.reading.positions).apart(route.target) <= NEAR {
                return self.finish(now, Outcome::Arrived);
            }
            if let Err(refusal) = self.check_lift(route) {
                return self.finish(now, Outcome::Refused(refusal));
            }
        }
        let is_permitted = facts.permit.is_some_and(|permit| permit.allows(now, route.direction));
        // The supply rises after a sleep. A weak one is good enough after a
        // while, and at once on the way back from an obstacle.
        let limits = &self.profile.supply;
        let is_first = matches!(route.goal, Goal::Descend | Goal::Rise | Goal::Travel);
        let least = if is_first && now.since(since) < RECOVERY { limits.good } else { limits.lowest };
        let is_powered = self.reading.supply >= least;
        if is_free && is_stored && self.reading.is_ready && is_permitted && is_powered {
            let mut way = route;
            if matches!(route.goal, Goal::Escape | Goal::Rise) {
                let height = middle(self.reading.positions).way(Direction::Up, route.target);
                // The lower leg is at 0, so that the desk becomes level.
                let tilt = self.reading.travelled.difference().saturating_sub(self.skew);
                let start = Legs { one: tilt.max(0_i32), two: tilt.saturating_neg().max(0_i32) }.map(Steps::new);
                self.sensors.set(start);
                self.reading.positions = start;
                // Both legs rise, whatever the tilt is.
                way.target = start.one.max(start.two).onward(Direction::Up, height);
            }
            if ticket.is_some() && !matches!(route.goal, Goal::Descend | Goal::Land | Goal::Raise) {
                self.lifetime.movements = self.lifetime.movements.saturating_add(1);
            }
            self.descent = match way.direction {
                Direction::Down => self.descent.or_else(|| Some(middle(self.reading.travelled))),
                Direction::Up => None,
            };
            let cruise = self.cruise(way);
            let mut run = Run::new(self.profile, now, way, self.reading.positions, cruise);
            if way.goal == Goal::Travel {
                let [down, up] = self.pushes;
                let push = if way.direction == Direction::Down { down } else { up };
                let kind = Kind { cruise, is_pushed: push != Legs::default() };
                run.compare(self.profile, self.lessons(way.direction), self.reading.pressures, kind);
                let [sinking, rising] = self.models;
                run.push(self.profile, push, if way.direction == Direction::Down { sinking } else { rising });
                run.follow(cruise);
                let [falling, lifting] = self.normals;
                run.observe(if way.direction == Direction::Down { falling } else { lifting });
                let [falls, rises] = self.runs;
                run.aim(if way.direction == Direction::Down { falls } else { rises });
            }
            self.state = State::Moving(run, ticket);
            return;
        }
        if now.since(since) >= PATIENCE {
            if is_stored {
                let refusal = if is_powered { Refusal::NotReady } else { Refusal::Supply };
                self.finish(now, Outcome::Refused(refusal));
            } else {
                if self.note.is_resting {
                    // A new number lets the flash try it again.
                    self.note_rest(self.note.place);
                }
                self.complaint = Some(Fault::Storage);
                self.fail(now, Fault::Storage);
            }
        }
    }

    /// Get the seconds until the desk may lift, `None` if that is not known.
    fn waiting(&self, now: Moment) -> Option<u16> {
        if self.is_warm || self.is_unmeasured {
            return None;
        }
        let rest = self.profile.supply.rest.micros();
        let supply = self.is_weak.map_or(0, |since| rest.saturating_sub(now.since(since).micros()));
        let micros = self.budget.wait(now, &self.profile.budget).micros().max(supply);
        Some(micros.div_ceil(1_000_000).saturating_cast())
    }

    /// Get the steps by which the desk may always lift: a part of the way that
    /// it has come down, once. Nobody has to stay below a desk that is too hot
    /// to lift.
    fn way_back(&self) -> Option<u32> {
        let way = middle(self.reading.travelled).way(Direction::Up, self.descent?).min(self.profile.back_off);
        (way > NEAR).then_some(way)
    }

    /// Forget everything, if the desk rests.
    fn wipe(&mut self, now: Moment) {
        if self.is_resting() {
            self.forget();
            self.budget = Budget::new(now, Recent::default());
            self.floor = None;
            self.has_reference = false;
            self.lifetime = Lifetime::default();
            self.worked = Span::ZERO;
            self.note_rest(None);
        }
    }
}

/// Whether the desk can be at these `positions`.
fn is_possible(profile: &Profile, positions: Legs<Steps>) -> bool {
    let slack = profile.guard.overrun;
    let lowest = Steps::REFERENCE.onward(Direction::Down, slack);
    let highest = profile.travel.highest.onward(Direction::Up, slack);
    positions.all(|&position| (lowest..=highest).contains(&position))
        && positions.one.apart(positions.two) <= profile.guard.crooked
}

/// Get the way of a leg.
const fn own(leg: Leg, ways: Legs<u32>) -> u32 {
    match leg {
        Leg::One => ways.one,
        Leg::Two => ways.two,
    }
}

/// Get the mean of both positions.
const fn middle(positions: Legs<Steps>) -> Steps {
    Steps::new(positions.one.get().saturating_add(positions.two.get()).div_euclid(2))
}
