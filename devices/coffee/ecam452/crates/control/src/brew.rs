//! Brew unit with its motor, two direction relays and an encoder.

mod speed;

use crate::job::{Call, Clearance, Slot};
use ecam_model::{
    demand::{Direction, Order, Stroke},
    fault::Fault,
    observation::Inputs,
    report::Progress,
    settings::{Coasts, Strokes},
    time::Millis,
};
use speed::Speed;

/// Time from the relay to the motor in milliseconds.
const ENGAGE: u32 = 50;
/// Shortest and longest time from the motor to the relay in milliseconds.
const BRAKE: (u32, u32) = (500, 1_500);
/// Time without an edge after which a unit without its motor stands still, in
/// milliseconds.
const STANDING: u32 = 250;
/// Time between two relays in milliseconds, as long as before the motor.
const PAUSE: u32 = ENGAGE;
/// Longest movement in milliseconds, below the limit of the guard.
const LONGEST: u32 = 9_000;
/// Time without an edge after which the motor is blocked, in milliseconds.
const STALL: u32 = 500;
/// Time in which the motor may start without an edge, in milliseconds. With
/// [`STALL`] it is the 1000 ms of the original.
const START: u32 = 500;
/// Most movements of a job.
const LEGS: u8 = 4;

/// Position for the removal of the brew unit.
const PARK: u16 = 143;
/// Distance to a position that is good enough.
const TOLERANCE: u16 = 21;
/// Lowest position in which the upper switch can report pressure.
const LOWEST: u16 = 345;
/// Highest empty stroke.
const HIGHEST: u16 = 491;
/// Longest coast to [`PARK`].
const LONGEST_PARK: u16 = 56;
/// Longest coast to any other position.
const LONGEST_MOVE: u16 = 49;

/// Drive of the brew unit. The motor never runs without a relay and there is
/// never more than one relay on.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Drive {
    /// Relay and motor on.
    Motor(Direction),
    /// Only the relay on.
    Relay(Direction),
    /// Off.
    #[default]
    Rest,
}

impl Drive {
    /// Get the relay that is on.
    #[inline]
    #[must_use = "the drive is only read"]
    pub const fn direction(self) -> Option<Direction> {
        match self {
            Self::Motor(direction) | Self::Relay(direction) => Some(direction),
            Self::Rest => None,
        }
    }

    /// Whether the motor is on.
    #[inline]
    #[must_use = "the drive is only read"]
    pub const fn is_on(self) -> bool { matches!(self, Self::Motor(_)) }
}

/// What the brew unit sees.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Seen<'inputs> {
    /// Whether the unit may move.
    pub clearance: Clearance,
    /// Encoder edges, wrapping.
    pub encoder:   u32,
    /// Filtered inputs.
    pub inputs:    &'inputs Inputs,
}

/// Next part of a job.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Next {
    /// The unit is where it should be.
    Arrived,
    /// The job cannot be finished.
    Impossible(Fault),
    /// Move.
    Move(Direction),
}

/// Running job.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Goal {
    /// Start of the present movement.
    began:       Millis,
    /// Whether a movement reached its end and needs no other one.
    has_ended:   bool,
    /// Whether the motor stalled in the last movement, which then teaches
    /// nothing.
    has_stalled: bool,
    /// Movements so far.
    legs:        u8,
    /// Content of the job.
    stroke:      Stroke,
}

/// Phase of a movement.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase {
    /// Motor off, relay on until the unit stands still.
    Brake(Direction),
    /// Relay on, motor off.
    Engage(Direction),
    /// Off.
    Rest,
    /// Motor on.
    Run(Direction),
}

/// Brew unit.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Brew {
    /// Distances that the unit moves on after its motor is off.
    coasts:     Coasts,
    /// Last encoder edge.
    edge:       Millis,
    /// Last count of the encoder.
    encoder:    Option<u32>,
    /// Running job.
    goal:       Option<Goal>,
    /// Whether the last job passed the empty stroke without pressure.
    is_missing: bool,
    /// Phase.
    phase:      Phase,
    /// Position in encoder edges above home, once it is known.
    position:   Option<u16>,
    /// Start of the phase.
    since:      Millis,
    /// Last job.
    slot:       Slot,
    /// Speed.
    speed:      Speed,
    /// Learned empty strokes.
    strokes:    Option<Strokes>,
}

impl Brew {
    /// Advance the phase.
    fn advance(&mut self, now: Millis, inputs: &Inputs) {
        let elapsed = now.since(self.since);
        match self.phase {
            Phase::Brake(direction) => {
                if let Some(fault) = self.exceeded(inputs) {
                    self.fail(fault);
                }
                let (shortest, longest) = BRAKE;
                if elapsed >= longest || elapsed >= shortest && now.since(self.edge) >= STANDING {
                    self.learn_coast(direction);
                    self.enter(now, Phase::Rest);
                }
            },
            Phase::Engage(direction) if elapsed >= ENGAGE => self.enter(now, Phase::Run(direction)),
            Phase::Engage(_) => {},
            Phase::Rest => self.plan(now, inputs),
            Phase::Run(direction) => match self.watch(now, direction, inputs) {
                Some(Next::Arrived | Next::Move(_)) => self.brake(now),
                Some(Next::Impossible(fault)) => {
                    self.fail(fault);
                    self.brake(now);
                },
                None => {},
            },
        }
    }

    /// End the movement.
    const fn brake(&mut self, now: Millis) {
        match self.phase {
            Phase::Brake(_) | Phase::Rest => {},
            // The relay has not switched a current yet.
            Phase::Engage(_) => self.enter(now, Phase::Rest),
            Phase::Run(direction) => self.enter(now, Phase::Brake(direction)),
        }
    }

    /// Get the learned coasts.
    pub(crate) const fn coasts(&self) -> Coasts { self.coasts }

    /// Begin `phase`.
    const fn enter(&mut self, now: Millis, phase: Phase) {
        self.phase = phase;
        self.since = now;
    }

    /// Get the fault of a unit that rose beyond its empty stroke.
    fn exceeded(&self, inputs: &Inputs) -> Option<Fault> {
        let is_rising = matches!(self.phase, Phase::Brake(Direction::Up) | Phase::Run(Direction::Up));
        let Strokes { count: _, first: _, sum: _, tolerance, top } = self.strokes?;
        let is_beyond = self.position? > top.saturating_add(tolerance.into());
        match (is_rising && is_beyond && !self.is_missing && self.goal.is_some(), inputs.pressed) {
            (false, _) => None,
            (true, false) => Some(Fault::BrewMissing),
            (true, true) => Some(Fault::BrewOvershoot),
        }
    }

    /// Give the job up.
    fn fail(&mut self, fault: Fault) {
        self.is_missing = fault == Fault::BrewMissing;
        self.goal = None;
        self.slot.fail(fault);
    }

    /// Whether the upper switch reports pressure where no coffee can be.
    fn is_blocked(&self, inputs: &Inputs) -> bool {
        inputs.pressed && self.strokes.is_some() && self.position.is_some_and(|edges| (1..LOWEST).contains(&edges))
    }

    /// Whether the unit moves or is about to.
    pub(crate) const fn is_busy(&self) -> bool { self.goal.is_some() || !matches!(self.phase, Phase::Rest) }

    /// Whether a unit that moves in `direction` coasts to the position of
    /// `stroke` from here.
    fn is_near(&self, stroke: Stroke, direction: Direction) -> bool {
        let (Some(position), Some(aim)) = (self.position, target(stroke)) else { return false };
        if self.speed.is_zero() {
            return false;
        }
        let Coasts { down, missing, park, up } = self.coasts;
        match (stroke, direction) {
            (Stroke::Park, Direction::Up) => false,
            (_, Direction::Up) => position.saturating_add(up) >= aim,
            (Stroke::Park, Direction::Down) => {
                position.saturating_sub(if self.is_missing { missing } else { park }) <= aim
            },
            (_, Direction::Down) => position > down && position.saturating_sub(down) <= aim,
        }
    }

    /// Learn the coast after the first movement of a job in `direction`.
    fn learn_coast(&mut self, direction: Direction) {
        let Some((Goal { began: _, has_ended: _, has_stalled: false, legs: 1, stroke }, position)) =
            self.goal.zip(self.position)
        else {
            return;
        };
        let Some(aim) = target(stroke) else { return };
        let is_missing = self.is_missing;
        let Coasts { ref mut down, ref mut missing, ref mut park, ref mut up } = self.coasts;
        let (coast, longest, error) = match (stroke, direction) {
            (Stroke::Park, Direction::Down) if is_missing => (missing, LONGEST_PARK, (aim, position)),
            (Stroke::Park, Direction::Down) => (park, LONGEST_PARK, (aim, position)),
            (Stroke::Park, Direction::Up) => return,
            (_, Direction::Down) => (down, LONGEST_MOVE, (aim, position)),
            (_, Direction::Up) => (up, LONGEST_MOVE, (position, aim)),
        };
        // Half of the error counts.
        let (far, near) = error;
        let doubled = coast.saturating_mul(2).saturating_add(far).saturating_sub(near);
        if doubled > 1 {
            *coast = doubled.wrapping_shr(1);
        }
        *coast = (*coast).min(longest);
    }

    /// Learn the position of a unit that presses without coffee.
    fn learn_stroke(&mut self, inputs: &Inputs) {
        let Some(position) = self.position.filter(|_| inputs.pressed) else { return };
        let learned = self.strokes.map(|known| known.learned(position));
        self.strokes = learned.or_else(|| Strokes::new(position));
    }

    /// Create a brew unit with its learned values. Without a stroke the coasts
    /// are not valid, either.
    pub(crate) fn new(strokes: Option<Strokes>, coasts: Coasts) -> Self {
        Self {
            coasts: if strokes.is_some() { coasts } else { Coasts::default() },
            edge: Millis::START,
            encoder: None,
            goal: None,
            is_missing: false,
            phase: Phase::Rest,
            position: None,
            since: Millis::START,
            slot: Slot::new(),
            speed: Speed::default(),
            strokes,
        }
    }

    /// Get the next part of the job of `goal`.
    fn next(&self, goal: Goal, inputs: &Inputs) -> Next {
        if inputs.home && inputs.pressed {
            return Next::Impossible(Fault::BrewSwitches);
        }
        match goal.stroke {
            Stroke::Home if inputs.home => Next::Arrived,
            _ if goal.has_ended => Next::Arrived,
            Stroke::Home => Next::Move(Direction::Down),
            Stroke::Measure | Stroke::Move(_) | Stroke::Park | Stroke::Press => {
                let Some(position) = self.position else { return Next::Move(Direction::Down) };
                match target(goal.stroke) {
                    Some(aim) if position.abs_diff(aim) <= TOLERANCE => Next::Arrived,
                    Some(aim) if position > aim => Next::Move(Direction::Down),
                    _ if self.is_blocked(inputs) => Next::Impossible(Fault::BrewBlocked),
                    _ if inputs.pressed => Next::Arrived,
                    Some(_) | None => Next::Move(Direction::Up),
                }
            },
        }
    }

    /// Start the next movement of the job or finish it.
    fn plan(&mut self, now: Millis, inputs: &Inputs) {
        if now.since(self.since) < PAUSE {
            return;
        }
        let Some(goal) = self.goal else { return };
        match self.next(goal, inputs) {
            Next::Arrived => {
                if goal.stroke == Stroke::Measure && !goal.has_stalled {
                    self.learn_stroke(inputs);
                }
                self.is_missing = false;
                self.goal = None;
                self.slot.finish();
            },
            Next::Impossible(fault) => self.fail(fault),
            Next::Move(_) if goal.legs >= LEGS => self.fail(Fault::BrewTries),
            Next::Move(direction) => {
                self.goal = Some(Goal { began: now, has_stalled: false, legs: goal.legs.saturating_add(1), ..goal });
                self.enter(now, Phase::Engage(direction));
            },
        }
    }

    /// Get the position in encoder edges above home.
    pub(crate) const fn position(&self) -> Option<u16> { self.position }

    /// Get the progress.
    pub(crate) const fn progress(&self) -> Progress { self.slot.progress() }

    /// Replace the coasts.
    pub(crate) const fn set_coasts(&mut self, coasts: Coasts) { self.coasts = coasts; }

    /// Replace the learned strokes. `None` lets the next empty one begin anew,
    /// with the coasts of a new machine.
    pub(crate) fn set_strokes(&mut self, strokes: Option<Strokes>) {
        self.strokes = strokes;
        if strokes.is_none() {
            self.coasts = Coasts::default();
        }
    }

    /// Advance the job and get the drive.
    pub(crate) fn step(&mut self, now: Millis, order: Option<Order<Stroke>>, seen: Seen<'_>) -> Drive {
        self.track(now, seen);
        match self.slot.call(order, seen.clearance) {
            Call::Continue => {},
            Call::Start(stroke) => {
                self.goal = Some(Goal { began: now, has_ended: false, has_stalled: false, legs: 0, stroke });
                self.brake(now);
            },
            Call::Stop => {
                self.goal = None;
                self.brake(now);
            },
        }
        self.advance(now, seen.inputs);
        match self.phase {
            Phase::Brake(direction) | Phase::Engage(direction) => Drive::Relay(direction),
            Phase::Rest => Drive::Rest,
            Phase::Run(direction) => Drive::Motor(direction),
        }
    }

    /// Get the learned empty strokes.
    pub(crate) const fn strokes(&self) -> Option<Strokes> { self.strokes }

    /// Get the thickness of the pressed coffee in encoder edges.
    pub(crate) fn thickness(&self, inputs: &Inputs) -> Option<u16> {
        let (Some(position), Some(strokes)) = (self.position, self.strokes) else { return None };
        inputs.pressed.then_some(strokes.top.saturating_sub(position))
    }

    /// Follow the encoder. The relay tells its direction.
    fn track(&mut self, now: Millis, seen: Seen<'_>) {
        let edges = seen.encoder.wrapping_sub(self.encoder.replace(seen.encoder).unwrap_or(seen.encoder));
        self.speed.step(now, edges);
        if edges > 0 {
            self.edge = now;
        }
        if seen.inputs.home {
            self.position = Some(0);
            return;
        }
        let distance = edges.saturating_cast();
        self.position = self.position.map(|position| match self.phase {
            Phase::Brake(Direction::Up) | Phase::Run(Direction::Up) => position.saturating_add(distance),
            Phase::Brake(Direction::Down) | Phase::Run(Direction::Down) => position.saturating_sub(distance),
            Phase::Engage(_) | Phase::Rest => position,
        });
    }

    /// Get why a movement in `direction` ends, `None` while it goes on. After a
    /// stall it is repeated.
    fn watch(&mut self, now: Millis, direction: Direction, inputs: &Inputs) -> Option<Next> {
        if inputs.home && inputs.pressed {
            return Some(Next::Impossible(Fault::BrewSwitches));
        }
        let goal = self.goal?;
        if let Some(fault) = self.exceeded(inputs) {
            return Some(Next::Impossible(fault));
        }
        match direction {
            Direction::Up if self.is_blocked(inputs) => {
                return Some(Next::Impossible(Fault::BrewBlocked));
            },
            Direction::Up if inputs.pressed => {
                // A unit on its way to the removal turns here.
                self.goal = Some(Goal { has_ended: goal.stroke != Stroke::Park, ..goal });
                return Some(Next::Arrived);
            },
            Direction::Down if inputs.home => return Some(Next::Arrived),
            Direction::Down | Direction::Up if self.is_near(goal.stroke, direction) => return Some(Next::Arrived),
            Direction::Down | Direction::Up => {},
        }
        let is_unknown = direction == Direction::Up && self.strokes.is_none();
        if now.since(goal.began) >= LONGEST {
            let fault = if is_unknown { Fault::BrewMissing } else { Fault::BrewTimeout };
            return Some(Next::Impossible(fault));
        }
        let moved = self.edge.max(self.since.after(START));
        if now.since(moved) < STALL {
            return None;
        }
        let is_beyond = direction == Direction::Up && self.position.is_some_and(|edges| edges >= HIGHEST);
        if is_beyond {
            return Some(Next::Impossible(Fault::BrewMissing));
        }
        if goal.legs >= LEGS {
            return Some(Next::Impossible(Fault::BrewStall));
        }
        self.goal = Some(Goal { has_stalled: true, ..goal });
        Some(Next::Move(direction))
    }
}

/// Get the position in which `stroke` ends, `None` if a switch or the time ends
/// it.
fn target(stroke: Stroke) -> Option<u16> {
    match stroke {
        Stroke::Home | Stroke::Measure | Stroke::Press => None,
        Stroke::Move(position) => Some(position.min(HIGHEST)),
        Stroke::Park => Some(PARK),
    }
}

#[cfg(test)] mod tests;
