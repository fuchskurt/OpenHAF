//! Detection of obstacles from the obstacle sensors and the motor currents.
//!
//! The sensors have no known unit, so a window of the same movement is the
//! reference for the next readings.

pub mod course;
pub mod observer;
pub mod start;

use crate::sensors::Reading;
use course::{Course, Track};
use deskshift_model::{
    command::Direction,
    legs::Legs,
    settings::Sensitivity,
    time::{Moment, Span},
    units::{Level, Speed},
};
use start::{End, Kind, Launch, Lessons};

/// Interval of the values of the sensors.
const VALUE: Span = Span::from_millis(10);

/// Values of a reference window, 0.6 s.
const WINDOW: u32 = 60;

/// Time after which a window of the steady speed is full.
const FILLED: Span = Span::from_millis(620);

/// Interval of the values of the currents.
const BLOCK: Span = Span::from_millis(132);

/// Values in a row beyond the range that show an obstacle.
const REPEATS: u8 = 4;

/// Limits for a value that leaves the range of the last window.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Edge {
    /// Distance that counts at once.
    pub far:  i32,
    /// Distance that counts after four values in a row.
    pub near: i32,
}

/// Limits of the currents. A rise is the difference of two values in a row.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rise {
    /// Rises in a row, the lower and the higher one.
    pub pair:   [i32; 2],
    /// Single rise.
    pub single: i32,
    /// Rise over three values that counts when it is seen twice.
    pub slow:   Option<i32>,
}

/// Limits of a direction.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Way {
    /// Values beyond the range against which the desk presses.
    pub ahead:   Edge,
    /// Values beyond the other end of the range.
    pub behind:  Edge,
    /// Currents while the speed changes.
    pub coarse:  Rise,
    /// Currents at a steady speed.
    pub current: Rise,
}

/// Limits of the obstacle detection for the highest sensitivity.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Limits {
    /// Time after the start without a detection.
    pub blind:  Span,
    /// Time after the start in which the coarse limits of the currents count.
    pub coarse: Span,
    /// Limits downwards.
    pub down:   Way,
    /// Addition to the pairs of a high current upwards, and that current.
    pub heavy:  (i32, i32),
    /// Distance from the mean that counts at once if it also exceeds the
    /// range by 5 %.
    pub mean:   i32,
    /// Time after the start without a detection by the currents.
    pub onset:  Span,
    /// Additions to the edges and rises for a medium and a low sensitivity.
    pub relief: [Relief; 2],
    /// Time after a change of the speed for which it is not steady.
    pub settle: Span,
    /// Limits upwards.
    pub up:     Way,
}

/// Additions to the limits.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Relief {
    /// Addition to the rises.
    pub current: i32,
    /// Addition to the edges.
    pub edge:    i32,
}

/// Window of values.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Range {
    /// Number of values.
    count: u32,
    /// Highest value.
    high:  i32,
    /// Lowest value.
    low:   i32,
    /// Sum.
    sum:   i32,
}

impl Range {
    /// Window without a value.
    const EMPTY: Self = Self { count: 0, high: i32::MIN, low: i32::MAX, sum: 0 };

    /// Add a value.
    fn add(&mut self, value: i32) {
        self.count = self.count.saturating_add(1);
        self.high = self.high.max(value);
        self.low = self.low.min(value);
        self.sum = self.sum.saturating_add(value);
    }

    /// Get the mean.
    fn mean(self) -> i32 { self.sum.checked_div(self.count.saturating_cast()).unwrap_or(0) }

    /// Get the distance from the mean that is noise.
    fn noise(self) -> i32 { self.width().max(0_i32).saturating_mul(95).div_euclid(100) }

    /// Get the distance of both ends.
    const fn width(self) -> i32 { self.high.saturating_sub(self.low) }
}

/// Detection with one sensor.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Sensor {
    /// Values in a row beyond the range.
    beyond:    u8,
    /// Window that is being filled.
    filling:   Range,
    /// Last complete window.
    reference: Option<Range>,
}

impl Sensor {
    /// Sensor without values.
    const NEW: Self = Self { beyond: 0, filling: Range::EMPTY, reference: None };

    /// Whether a value shows an obstacle after the window `range`.
    fn judge(&mut self, range: Range, value: i32, direction: Direction, limits: &Limits, ease: i32) -> bool {
        let way = limits.way(direction);
        let above = value.saturating_sub(range.high);
        let below = range.low.saturating_sub(value);
        let (ahead, behind, offset) = match direction {
            Direction::Down => (below, above, range.mean().saturating_sub(value)),
            Direction::Up => (above, below, value.saturating_sub(range.mean())),
        };
        let noise = range.noise();
        let is_far = ahead > way.ahead.far.saturating_add(ease) || behind > way.behind.far.saturating_add(ease);
        let is_near = ahead > way.ahead.near.saturating_add(ease) || behind > way.behind.near.saturating_add(ease);
        self.beyond = if is_near { self.beyond.saturating_add(1) } else { 0 };
        is_far || self.beyond >= REPEATS || offset > limits.mean.saturating_add(ease).max(noise)
    }

    /// Take a value, and get whether it shows an obstacle. `ease` widens the
    /// limits.
    fn take(&mut self, value: i32, direction: Direction, limits: &Limits, ease: i32) -> bool {
        let known = self.reference;
        let is_hit = known.is_some_and(|range| self.judge(range, value, direction, limits, ease));
        self.filling.add(value);
        if self.filling.count >= WINDOW {
            self.reference = Some(self.filling);
            self.filling = Range::EMPTY;
        }
        is_hit
    }
}

/// Detection with the current of one motor.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
struct Current {
    /// Number of readings of the present value.
    count:  u32,
    /// Sum of the readings of the present value.
    sum:    u32,
    /// Last values, the newest first.
    values: [Option<i32>; 5],
}

impl Current {
    /// Add a reading.
    fn add(&mut self, level: Level) {
        self.count = self.count.saturating_add(1);
        self.sum = self.sum.saturating_add(level.get().into());
    }

    /// Finish a value, and get whether the last ones show an obstacle.
    fn finish(&mut self, rise: &Rise, extra: i32) -> bool {
        let mean: i32 = self.sum.checked_div(self.count).unwrap_or(0).saturating_cast();
        self.count = 0;
        self.sum = 0;
        self.values.rotate_right(1);
        let [ref mut newest, ..] = self.values;
        *newest = Some(mean);
        let [first, second, third, fourth, fifth] = self.values;
        let up = |new: Option<i32>, old: Option<i32>| {
            new.zip(old).map_or(0_i32, |(after, before)| after.saturating_sub(before))
        };
        let is_pair = |one: i32, other: i32| {
            let [low, high] = rise.pair.map(|limit| limit.saturating_add(extra));
            one.min(other) > low && one.max(other) > high
        };
        let single = rise.single.saturating_add(extra);
        let last = up(first, second);
        let is_slow = rise.slow.is_some_and(|limit| {
            let most = limit.saturating_add(extra);
            up(first, fourth) > most && up(second, fifth) > most
        });
        last > single || is_pair(last, up(second, third)) || is_slow
    }

    /// Get the last value.
    fn newest(&self) -> i32 { self.values.iter().flatten().next().copied().unwrap_or(0) }
}

impl Limits {
    /// Get the limits of a direction.
    const fn way(&self, direction: Direction) -> &Way {
        match direction {
            Direction::Down => &self.down,
            Direction::Up => &self.up,
        }
    }
}

/// Detection during one movement.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Detector {
    /// Start of the present value of the currents.
    block:     Moment,
    /// Last change of the speed.
    changed:   Moment,
    /// Currents of the motors.
    currents:  Legs<Current>,
    /// Direction.
    direction: Direction,
    /// Whether the speed stayed the same in the last frame.
    is_steady: bool,
    /// Start of the movement, `None` for one that does not begin at rest.
    launch:    Option<Launch>,
    /// Sensors.
    sensors:   Legs<Sensor>,
    /// Start.
    since:     Moment,
    /// Comparison with the last ways, `None` if this one has another speed.
    track:     Option<Track>,
    /// Time of the last value of the sensors.
    value:     Moment,
}

impl Detector {
    /// Compare the start with the known ones of `lessons`. The obstacle sensors
    /// are at `rest`, and the desk gets at most as fast as `cruise`.
    #[inline]
    pub fn compare(&mut self, limits: &Limits, lessons: &Lessons, rest: Legs<Level>, kind: Kind) {
        self.launch = Some(Launch::new(limits, lessons, rest, kind));
    }

    /// Note that the desk slows down. A start that is not over then is not a
    /// whole one, and the user may have ended it because of an obstacle.
    #[inline]
    pub const fn cut(&mut self) {
        if self.is_starting()
            && let Some(ref mut launch) = self.launch
        {
            launch.cut();
        }
    }

    /// Compare the way with the course of the last ones of this highest speed.
    #[inline]
    pub fn follow(&mut self, cruise: Speed) { self.track = Some(Track::new(cruise)); }

    /// Whether the way has left its course.
    #[inline]
    #[must_use = "the course has to be cleared then"]
    pub fn has_left(&self) -> bool { self.track.as_ref().is_some_and(Track::is_hit) }

    /// Whether there is no window of this movement yet.
    #[inline]
    #[must_use = "the state is only read"]
    pub const fn is_starting(&self) -> bool { self.sensors.one.reference.is_none() }

    /// Take a value of the start.
    fn launch(&mut self, reading: &Reading, limits: &Limits, relief: Relief) -> bool {
        self.launch.as_mut().is_some_and(|launch| launch.take(reading, self.direction, limits, relief))
    }

    /// Add a way that was free to its `course`.
    #[inline]
    pub fn learn(&self, course: &mut Course) {
        if let Some(ref track) = self.track {
            track.teach(course);
        }
    }

    /// Do not compare the way any more, because its speed has changed.
    #[inline]
    pub const fn lose(&mut self) { self.track = None; }

    /// Create a detection for a movement that starts `now`.
    #[inline]
    #[must_use = "the detection is only made"]
    pub fn new(now: Moment, direction: Direction) -> Self {
        Self {
            block: now,
            changed: now,
            currents: Legs::default(),
            direction,
            is_steady: false,
            launch: None,
            sensors: Legs { one: Sensor::NEW, two: Sensor::NEW },
            since: now,
            track: None,
            value: now,
        }
    }

    /// Take a `reading`, and get whether it shows an obstacle. `is_steady`
    /// tells whether the speed stays the same.
    #[inline]
    #[must_use = "the desk has to stop then"]
    pub fn take(
        &mut self,
        now: Moment,
        reading: &Reading,
        is_steady: bool,
        course: &Course,
        limits: &Limits,
        sensitivity: Sensitivity,
    ) -> bool {
        if !is_steady {
            self.changed = now;
        }
        if is_steady && !self.is_steady {
            // A window of the steady speed begins.
            self.sensors.one.filling = Range::EMPTY;
            self.sensors.two.filling = Range::EMPTY;
        }
        self.is_steady = is_steady;
        let [medium, low] = limits.relief;
        let relief = match sensitivity {
            Sensitivity::High => Relief { edge: 0, current: 0 },
            Sensitivity::Medium => medium,
            Sensitivity::Low => low,
        };
        if now.since(self.since) < limits.blind {
            self.block = now;
            let is_due = now.since(self.value) >= VALUE;
            if is_due {
                self.value = now;
            }
            return is_due && self.launch(reading, limits, relief);
        }
        let is_calm = now.since(self.changed) >= limits.settle.max(FILLED);
        let mut is_hit = false;
        if now.since(self.value) >= VALUE {
            self.value = now;
            if self.is_starting() {
                is_hit = self.launch(reading, limits, relief);
            }
            // A change of the speed shifts the values, so it doubles the
            // limits.
            let ease = if is_calm { relief.edge } else { relief.edge.saturating_add(limits.mean) };
            for (sensor, level) in
                [(&mut self.sensors.one, reading.pressures.one), (&mut self.sensors.two, reading.pressures.two)]
            {
                is_hit |= sensor.take(level.get().into(), self.direction, limits, ease);
            }
        }
        if now.since(self.since) < limits.onset {
            self.block = now;
            return is_hit;
        }
        let is_fine = is_calm && now.since(self.since) >= limits.coarse;
        self.currents.one.add(reading.currents.one);
        self.currents.two.add(reading.currents.two);
        if now.since(self.block) >= BLOCK {
            self.block = now;
            let way = limits.way(self.direction);
            let (addition, heavy) = limits.heavy;
            for (current, level) in
                [(&mut self.currents.one, reading.currents.one), (&mut self.currents.two, reading.currents.two)]
            {
                let is_heavy = self.direction == Direction::Up && i32::from(level.get()) >= heavy;
                let extra = if is_heavy { addition } else { 0_i32 };
                is_hit |= if is_fine {
                    current.finish(&way.current, relief.current.saturating_add(extra))
                } else {
                    current.finish(&way.coarse, 0)
                };
            }
            if is_calm
                && !self.is_starting()
                && let Some(ref mut track) = self.track
            {
                let currents = [&self.currents.one, &self.currents.two].map(Current::newest);
                let windows =
                    [&self.sensors.one, &self.sensors.two].map(|sensor| sensor.reference.unwrap_or(Range::EMPTY));
                let noise = windows.iter().map(|range| range.noise()).max().unwrap_or(0_i32);
                let sensors = windows.map(Range::mean);
                let ([one, two], [three, four]) = (currents, sensors);
                let forces = [one, two, three, four].map(i32::saturating_cast);
                is_hit |= track.take((forces, noise, reading.positions.one), course, self.direction, limits, relief);
            }
        }
        is_hit
    }

    /// Add the start of a movement that was `Free` to `lessons`. An obstacle in
    /// the start clears them, because the load may be another one.
    #[inline]
    pub fn teach(&self, limits: &Limits, lessons: &mut Lessons, end: End) {
        if let Some(ref launch) = self.launch {
            launch.teach(limits, lessons, end, self.is_starting());
        }
    }
}
