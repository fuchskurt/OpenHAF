//! Obstacles in the start of a movement, before it has a window of its own.
//!
//! The desk remembers what its last free starts looked like. Another one that
//! leaves their range shows an obstacle.

use super::{Limits, REPEATS, Relief};
use crate::sensors::Reading;
use deskshift_model::{
    command::Direction,
    legs::Legs,
    units::{Duty, Level, Speed},
};

/// Free starts with the same speed and load that show what one looks like.
const LESSONS: usize = 3;

/// Starts that the desk remembers in each direction, for some speeds and loads.
const MEMORY: usize = LESSONS.strict_mul(8);

/// Highest and lowest values of a leg in a start, which do not show an
/// obstacle.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Extent {
    /// Highest current.
    pub current: i32,
    /// Most of the obstacle sensor above its value at rest.
    pub high:    i32,
    /// Most of the obstacle sensor below its value at rest.
    pub low:     i32,
}

impl Extent {
    /// Get the extent of both.
    fn join(self, other: Self) -> Self {
        Self {
            current: self.current.max(other.current),
            high:    self.high.max(other.high),
            low:     self.low.max(other.low),
        }
    }
}

/// How a movement begins, which changes what its start looks like.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Kind {
    /// Highest speed.
    pub cruise:    Speed,
    /// Whether the motors begin with the duties of the last start.
    pub is_pushed: bool,
}

/// What free starts in a direction look like, for the flash. They begin with
/// the duties of the start before.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Habit {
    /// Highest speed.
    pub cruise: Speed,
    /// Duties that have moved the legs.
    pub push:   Legs<Duty>,
    /// Obstacle sensors at rest.
    pub rest:   Legs<Level>,
    /// Values of the starts.
    pub seen:   Legs<Extent>,
}

/// Habits downwards and upwards.
pub type Habits = [Option<Habit>; 2];

/// Free start of the desk.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Lesson {
    /// How it began.
    kind: Kind,
    /// Obstacle sensors at rest, which show the load on the desk.
    rest: Legs<Level>,
    /// Values.
    seen: Legs<Extent>,
}

impl Lesson {
    /// Whether it was a start of this kind and with this load.
    fn is_like(&self, limits: &Limits, rest: Legs<Level>, kind: Kind) -> bool {
        let is_same = |&(then, now): &(Level, Level)| i32::from(then.get().abs_diff(now.get())) <= limits.mean;
        self.kind == kind && self.rest.zip(rest).all(is_same)
    }
}

/// Free starts of the desk in one direction, which show what a start looks like
/// before there is a window of the same movement. The newest is the first.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Lessons([Option<Lesson>; MEMORY]);

impl Lessons {
    /// Add a free start.
    const fn add(&mut self, lesson: Lesson) {
        self.0.rotate_right(1);
        let [ref mut newest, ..] = self.0;
        *newest = Some(lesson);
    }

    /// Get what free starts of this kind and load look like, `None`
    /// until there are enough.
    fn extent(&self, limits: &Limits, rest: Legs<Level>, kind: Kind) -> Option<Legs<Extent>> {
        let mut known = self.0.iter().flatten().filter(|lesson| lesson.is_like(limits, rest, kind)).take(LESSONS);
        (0..LESSONS).try_fold(Legs::<Extent>::default(), |sum, _| {
            Some(sum.zip(known.next()?.seen).map(|(one, other)| one.join(other)))
        })
    }

    /// Forget the starts of this kind and load.
    fn forget(&mut self, limits: &Limits, rest: Legs<Level>, kind: Kind) {
        for lesson in &mut self.0 {
            *lesson = lesson.filter(|start| !start.is_like(limits, rest, kind));
        }
    }

    /// Get what the last starts look like that began with the duties `push`,
    /// `None` until there are enough.
    #[inline]
    #[must_use = "the flash has to hold it"]
    pub fn habit(&self, limits: &Limits, push: Legs<Duty>) -> Option<Habit> {
        let [Some(Lesson { kind, rest, seen: _ }), ..] = self.0 else { return None };
        let seen = self.extent(limits, rest, kind).filter(|_| kind.is_pushed)?;
        Some(Habit { cruise: kind.cruise, push, rest, seen })
    }

    /// Whether the desk still knows the starts of a `habit`.
    #[inline]
    #[must_use = "the flash has to forget it otherwise"]
    pub fn knows(&self, limits: &Limits, habit: &Habit) -> bool {
        self.extent(limits, habit.rest, Kind { cruise: habit.cruise, is_pushed: true }).is_some()
    }

    /// Know what the starts of a `habit` look like.
    #[inline]
    #[must_use = "the starts are only made"]
    pub fn new(habit: Option<Habit>) -> Self {
        let mut lessons = Self::default();
        if let Some(Habit { cruise, push: _, rest, seen }) = habit {
            for _ in 0..LESSONS {
                lessons.add(Lesson { kind: Kind { cruise, is_pushed: true }, rest, seen });
            }
        }
        lessons
    }
}

/// Start of a movement.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Launch {
    /// Values in a row beyond the known starts.
    beyond: Legs<u8>,
    /// Whether the desk has slowed down in it.
    is_cut: bool,
    /// Whether an obstacle was seen in it.
    is_hit: bool,
    /// How it began.
    kind:   Kind,
    /// Known starts.
    known:  Option<Legs<Extent>>,
    /// Obstacle sensors at rest.
    rest:   Legs<Level>,
    /// This start.
    seen:   Legs<Extent>,
}

impl Launch {
    /// Note that the desk slows down in it.
    pub(super) const fn cut(&mut self) { self.is_cut = true; }

    /// Begin a start that the desk compares with the known ones of `lessons`.
    /// The obstacle sensors are at `rest`, and it is of this `kind`.
    pub(super) fn new(limits: &Limits, lessons: &Lessons, rest: Legs<Level>, kind: Kind) -> Self {
        let known = lessons.extent(limits, rest, kind);
        Self { beyond: Legs::default(), is_cut: false, is_hit: false, kind, known, rest, seen: Legs::default() }
    }

    /// Take a value of both legs, and get whether it shows an obstacle.
    pub(super) fn take(&mut self, reading: &Reading, direction: Direction, limits: &Limits, relief: Relief) -> bool {
        let way = limits.way(direction);
        // The speed changes, which widens the limits.
        let ease = relief.edge.saturating_add(limits.mean);
        let (above, below) = match direction {
            Direction::Down => (way.behind, way.ahead),
            Direction::Up => (way.ahead, way.behind),
        };
        let judge =
            |level: Level, rest: Level, current: Level, seen: &mut Extent, known: Option<Extent>, beyond: &mut u8| {
                let shift = i32::from(level.get()).saturating_sub(rest.get().into());
                let value = Extent {
                    current: current.get().into(),
                    high:    shift.max(0_i32),
                    low:     shift.saturating_neg().max(0_i32),
                };
                *seen = seen.join(value);
                let Some(usual) = known else { return false };
                let high = value.high.saturating_sub(usual.high).saturating_sub(ease);
                let low = value.low.saturating_sub(usual.low).saturating_sub(ease);
                let more = value.current.saturating_sub(usual.current).saturating_sub(relief.current);
                let is_near = high > above.near || low > below.near || more > way.coarse.single;
                *beyond = if is_near { beyond.saturating_add(1) } else { 0 };
                high > above.far || low > below.far || *beyond >= REPEATS
            };
        let known = self.known.map_or(Legs::both(None), |legs| legs.map(Some));
        let is_one = judge(
            reading.pressures.one,
            self.rest.one,
            reading.currents.one,
            &mut self.seen.one,
            known.one,
            &mut self.beyond.one,
        );
        let is_two = judge(
            reading.pressures.two,
            self.rest.two,
            reading.currents.two,
            &mut self.seen.two,
            known.two,
            &mut self.beyond.two,
        );
        self.is_hit = is_one || is_two;
        self.is_hit
    }

    /// Add this start to `lessons` if it was free and is over. An obstacle in
    /// it removes those like it, because the load may be another one.
    pub(super) fn teach(&self, limits: &Limits, lessons: &mut Lessons, end: End, is_starting: bool) {
        match end {
            End::Blocked if self.is_hit => lessons.forget(limits, self.rest, self.kind),
            End::Free if !is_starting && !self.is_cut => {
                lessons.add(Lesson { kind: self.kind, rest: self.rest, seen: self.seen });
            },
            End::Blocked | End::Free => {},
        }
    }
}

/// How a movement has ended for the detection.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum End {
    /// By an obstacle or a fault.
    Blocked,
    /// In another way.
    Free,
}
