//! Speeds of both legs on the way to a height.

use crate::speed::INTERVAL;
use deskshift_model::{
    command::Direction,
    legs::Legs,
    units::{Speed, Steps},
};

/// Difference of both legs in steps that is not corrected.
const LEVEL: u32 = 6;

/// Speed in steps per second that the leg ahead loses for each step beyond
/// [`LEVEL`].
const BRAKE: i32 = 4;

/// Speed in steps per second that a strained desk loses in an [`INTERVAL`].
const EASE: i32 = 10;

/// Speed in steps per second that a loaded desk gains in an [`INTERVAL`].
const CREEP: i32 = 4;

/// Highest change of the speed of a leg in an [`INTERVAL`] that levels the
/// desk, which the regulators can follow.
const SWING: i32 = 20;

/// Intervals without a rise of the speed after which the desk counts as
/// strained, 0.5 s.
const HELD: u8 = 25;

/// Intervals with a spare after which a desk that was strained gets faster
/// again, 2 s.
const RECOVERY: u8 = 100;

/// Values of the way.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Pacing {
    /// Highest change of the speed at the start in steps per second in a
    /// second.
    pub acceleration: i32,
    /// Speed at which the legs reach a height, for which `margin` is known.
    pub approach:     Speed,
    /// Highest change of the speed before a height in steps per second in a
    /// second, which the regulators can follow.
    pub arrival:      i32,
    /// Speed of a long way.
    pub cruise:       Speed,
    /// Speed in steps per second that the desk loses at the end for each step
    /// on its way to a height.
    pub fade:         i32,
    /// Change of the acceleration in an [`INTERVAL`] in steps per second in a
    /// second.
    pub jerk:         i32,
    /// Way in steps that a leg runs on at the speed `approach`.
    pub margin:       u32,
    /// Lowest speed.
    pub slowest:      Speed,
}

/// Whether motors and supply bear the speed, the worst one first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub enum Strain {
    /// They do not bear it.
    Excess,
    /// They bear no more.
    Full,
    /// They bear more if it rises slowly.
    Loaded,
    /// They bear it.
    #[default]
    None,
    /// They bear clearly more.
    Spare,
}

/// Way of both legs to a height.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Pace {
    /// Highest speed, which falls while the desk is strained.
    cruise:     Speed,
    /// Direction.
    direction:  Direction,
    /// Intervals in a row in which a strain has kept the speed from rising.
    held:       u8,
    /// Whether the desk slows down before the height.
    is_braking: bool,
    /// Last speeds of both legs.
    legs:       Legs<Speed>,
    /// Present change of the speed in an [`INTERVAL`] while it rises.
    rate:       i32,
    /// Legs that have reached the height.
    reached:    Legs<bool>,
    /// Additions to the way on which each leg runs on.
    runs:       Legs<i32>,
    /// Intervals in a row with a spare.
    spare:      u8,
    /// Speed of the desk.
    speed:      Speed,
    /// Height.
    target:     Steps,
    /// Highest speed without a strain.
    wish:       Speed,
}

impl Pace {
    /// Set the additions to the way on which each leg runs on.
    #[inline]
    pub const fn aim(&mut self, runs: Legs<i32>) { self.runs = runs; }

    /// Whether the desk slows down before the height.
    #[inline]
    #[must_use = "the speed is only read"]
    pub const fn is_braking(&self) -> bool { self.is_braking }

    /// Whether the speed stays the same.
    #[inline]
    #[must_use = "the speed is only read"]
    pub fn is_steady(&self) -> bool { self.speed == self.cruise && !self.is_braking }

    /// Whether a strain keeps the desk from its speed.
    #[inline]
    #[must_use = "the speed is only read"]
    pub fn is_strained(&self) -> bool { self.cruise < self.wish || self.held >= HELD }

    /// Take the `positions` of a frame, and get whether both legs are there.
    #[inline]
    #[must_use = "the motors have to stop then"]
    pub fn is_there(&mut self, pacing: &Pacing, positions: Legs<Steps>) -> bool {
        let left = positions.zip(self.runs).map(|(position, run)| {
            position.way(self.direction, self.target) <= pacing.margin.saturating_add_signed(run)
        });
        self.reached = left.zip(self.reached).map(|(now, before)| now || before);
        self.reached.all(|&is_there| is_there)
    }

    /// Go on at most as fast as `cruise`, and get whether that is new.
    #[inline]
    #[must_use = "another speed needs other forces"]
    pub fn limit(&mut self, pacing: &Pacing, cruise: Speed) -> bool {
        let wish = cruise.min(pacing.cruise).max(pacing.slowest);
        let is_new = wish != self.wish;
        if is_new {
            self.wish = wish;
            self.cruise = wish;
        }
        is_new
    }

    /// Start a way, at most as fast as `cruise`.
    #[inline]
    #[must_use = "the way is only made"]
    pub fn new(pacing: &Pacing, direction: Direction, target: Steps, cruise: Speed) -> Self {
        Self {
            cruise: cruise.min(pacing.cruise),
            direction,
            held: 0,
            is_braking: false,
            legs: Legs::both(pacing.slowest),
            rate: 0_i32,
            reached: Legs::both(false),
            spare: 0,
            runs: Legs::both(0_i32),
            speed: pacing.slowest,
            target,
            wish: cruise.min(pacing.cruise),
        }
    }

    /// Get the legs that have reached the height.
    #[inline]
    #[must_use = "the legs are only read"]
    pub const fn reached(&self) -> Legs<bool> { self.reached }

    /// Go on to another height in the same direction, and get whether the way
    /// is long enough.
    #[inline]
    #[must_use = "the desk has to stop first otherwise"]
    pub fn redirect(&mut self, pacing: &Pacing, positions: Legs<Steps>, target: Steps) -> bool {
        if target == self.target {
            // The legs are always a little ahead of the last speed.
            return true;
        }
        let left = positions.map(|position| position.way(self.direction, target));
        let is_far = braking(pacing, left.one.min(left.two).saturating_sub(pacing.margin)) >= self.speed;
        let is_possible = is_far && self.reached == Legs::both(false);
        if is_possible {
            self.target = target;
        }
        is_possible
    }

    /// Speed up, softly at the start and before the highest speed.
    fn rise(&mut self, pacing: &Pacing, limit: Speed) {
        if self.speed > self.cruise {
            // The user wants less.
            self.rate = 0_i32;
            self.speed = self.speed.change(gain(pacing.arrival).saturating_neg()).max(self.cruise);
            return;
        }
        let step = gain(pacing.jerk).max(1_i32);
        let gap = self.cruise.min(limit).get().saturating_sub(self.speed.get()).max(0_i32);
        // Twice the rise of the speed until the change is over, in steps.
        let rest = self.rate.saturating_mul(self.rate.saturating_add(step));
        self.rate = if rest >= gap.saturating_mul(step).saturating_mul(2) {
            self.rate.saturating_sub(step).max(step)
        } else {
            self.rate.saturating_add(step).min(gain(pacing.acceleration))
        }
        .min(gap);
        self.speed = self.speed.change(self.rate);
    }

    /// Get the speeds of both legs, once in an [`INTERVAL`].
    #[inline]
    #[must_use = "the motors need the speeds"]
    pub fn step(&mut self, pacing: &Pacing, positions: Legs<Steps>, strain: Strain) -> Legs<Speed> {
        let floor = pacing.slowest;
        let ways = positions.map(|position| position.way(self.direction, self.target));
        let limit = braking(pacing, ways.one.min(ways.two).saturating_sub(pacing.margin));
        self.spare = if strain == Strain::Spare { self.spare.saturating_add(1) } else { 0 };
        if self.spare >= RECOVERY {
            self.cruise = self.cruise.change(EASE).min(self.wish);
        }
        match strain {
            Strain::None | Strain::Spare => self.rise(pacing, limit),
            // The user wants less.
            Strain::Full | Strain::Loaded if self.speed > self.cruise => self.rise(pacing, limit),
            Strain::Full => self.rate = 0_i32,
            Strain::Loaded => {
                self.rate = CREEP;
                self.speed = self.speed.change(CREEP).min(self.cruise);
            },
            Strain::Excess => {
                self.rate = 0_i32;
                self.speed = self.speed.change(EASE.saturating_neg()).max(floor);
                self.cruise = self.speed.min(self.wish);
            },
        }
        self.is_braking = limit < self.cruise;
        let is_held = matches!(strain, Strain::Full | Strain::Loaded) && self.speed < self.cruise.min(limit);
        self.held = if is_held { self.held.saturating_add(1) } else { 0 };
        // Another height goes on from the real speed.
        self.speed = self.speed.min(limit);
        let speed = self.speed;
        // The leg ahead waits: the other one may have no reserve. Only for what
        // the leg ahead cannot lose any more the other one gets faster.
        let brake = |own: u32, other: u32| -> i32 {
            let ahead: i32 = other.saturating_sub(own).saturating_sub(LEVEL).saturating_cast();
            ahead.saturating_mul(BRAKE)
        };
        let reserve = speed.get().saturating_sub(floor.get());
        let wanted = Legs { one: (ways.one, ways.two), two: (ways.two, ways.one) }.map(|(own, other)| {
            let rest = brake(other, own).saturating_sub(reserve).max(0_i32).min(floor.get());
            speed.change(brake(own, other).saturating_neg()).max(floor).change(rest)
        });
        // The speed of the desk itself changes softly enough.
        self.legs = wanted.zip(self.legs).map(|(next, last)| {
            let (least, most) = (last.change(SWING.saturating_neg()), last.change(SWING));
            next.max(least).min(most)
        });
        self.legs
    }
}

/// Get the highest speed from which the desk slows down within `left` steps:
/// evenly at first, and less and less at the end.
fn braking(pacing: &Pacing, left: u32) -> Speed {
    let (approach, arrival, fade) = (pacing.approach, pacing.arrival, pacing.fade);
    let way: i32 = left.saturating_cast();
    // From this speed on the change fades.
    let soft = arrival.checked_div(fade).unwrap_or(0_i32).max(approach.get());
    let tail = soft.saturating_sub(approach.get()).checked_div(fade).unwrap_or(0_i32);
    if way <= tail {
        return approach.change(way.saturating_mul(fade));
    }
    let square = way.saturating_sub(tail).saturating_mul(arrival).saturating_mul(2);
    Speed::new(square.saturating_add(soft.saturating_mul(soft)).isqrt())
}

/// Get the change of the speed in an [`INTERVAL`] for a change in a second.
const fn gain(change: i32) -> i32 {
    change.saturating_mul(INTERVAL.micros().div_euclid(1_000).saturating_cast()).div_euclid(1_000)
}

#[cfg(test)]
mod tests {
    use super::{Pace, Pacing, Strain};
    use alloc::vec::Vec;
    use core::iter::repeat_with;
    use deskshift_model::{
        command::Direction,
        legs::Legs,
        units::{Speed, Steps},
    };

    /// Values of the tests.
    const PACING: Pacing = Pacing {
        acceleration: 1_000,
        approach:     Speed::new(100),
        arrival:      300,
        cruise:       Speed::new(600),
        fade:         1,
        jerk:         100,
        margin:       2,
        slowest:      Speed::new(100),
    };

    /// Follow a way with legs that keep their speeds, and get the positions and
    /// the highest speed.
    fn follow(from: Legs<i32>, target: i32, direction: Direction) -> (Legs<i32>, i32, u32) {
        let mut pace = Pace::new(&PACING, direction, Steps::new(target), PACING.cruise);
        let mut places = from.map(|place| place.strict_mul(1_000));
        let mut fastest = 0_i32;
        for step in 0_u32..5_000 {
            let positions = places.map(|place| Steps::new(place.strict_div(1_000)));
            if pace.is_there(&PACING, positions) {
                return (places.map(|place| place.strict_div(1_000)), fastest, step);
            }
            let speeds = pace.step(&PACING, positions, Strain::None);
            fastest = fastest.max(speeds.one.get());
            let reached = pace.reached();
            places = places.zip(speeds).zip(reached).map(|((place, speed), is_there)| {
                let way = if is_there { 0_i32 } else { speed.get().strict_mul(20) };
                if direction == Direction::Up { place.strict_add(way) } else { place.strict_sub(way) }
            });
        }
        (from, fastest, 5_000)
    }

    #[test]
    fn a_long_way_has_three_parts() {
        for (from, target, direction) in
            [(1_000_i32, 5_000_i32, Direction::Up), (5_000_i32, 1_000_i32, Direction::Down)]
        {
            let (ends, fastest, steps) = follow(Legs::both(from), target, direction);
            assert!(ends.all(|end| end.abs_diff(target) <= 2), "{direction:?}: it stops in time: {ends:?}");
            assert_eq!(fastest, 600_i32, "{direction:?}: full speed");
            assert!((335..420).contains(&steps), "{direction:?}: {steps} steps");
        }
    }

    /// Get the speeds of level legs on a way of this length.
    fn speeds(way: i32) -> Vec<i32> {
        let mut pace = Pace::new(&PACING, Direction::Up, Steps::new(way), PACING.cruise);
        let mut travelled = 0_i32;
        let mut seen = Vec::new();
        loop {
            let positions = Legs::both(Steps::new(travelled.strict_div(1_000)));
            if pace.is_there(&PACING, positions) {
                return seen;
            }
            let speed = pace.step(&PACING, positions, Strain::None).one.get();
            seen.push(speed);
            travelled = travelled.strict_add(speed.strict_mul(20));
        }
    }

    #[test]
    fn it_starts_and_arrives_softly() {
        for way in [40_i32, 156_i32, 500_i32, 4_000_i32] {
            let seen = speeds(way);
            let changes: Vec<_> =
                seen.windows(2).map(|pair| pair.iter().rev().copied().reduce(i32::strict_sub)).collect();
            for change in changes.iter().flatten() {
                assert!((-24_i32..=20_i32).contains(change), "{way} steps: {change} at once in {seen:?}");
            }
            for pair in changes.iter().flatten().collect::<Vec<_>>().windows(2) {
                let is_soft = !matches!(*pair, [&before, &after] if before >= 0_i32 && after > before.strict_add(2));
                assert!(is_soft, "{way} steps: {pair:?} in {seen:?}");
            }
            assert!(seen.last().is_some_and(|&last| last <= 120_i32), "{way} steps: slowly at the end: {seen:?}");
        }
    }

    #[test]
    fn another_height_does_not_jump_to_the_old_speed() {
        let mut pace = Pace::new(&PACING, Direction::Up, Steps::new(2_000), PACING.cruise);
        let far = Legs::both(Steps::new(0));
        for _ in 0_u8..60 {
            let _speeds = pace.step(&PACING, far, Strain::None);
        }
        let near = Legs::both(Steps::new(1_980));
        let slow = pace.step(&PACING, near, Strain::None).one.get();
        assert!(pace.redirect(&PACING, near, Steps::new(9_000)), "there is a way");
        let next = pace.step(&PACING, near, Strain::None).one.get();
        assert!(next <= slow.strict_add(4), "from {slow} to {next}");
    }

    #[test]
    fn crooked_legs_get_level() {
        let (ends, ..) = follow(Legs { one: 1_100_i32, two: 1_000_i32 }, 4_000_i32, Direction::Up);
        assert!(ends.one.abs_diff(ends.two) <= 7, "{ends:?}");
        let (down, ..) = follow(Legs { one: 4_100_i32, two: 4_000_i32 }, 1_000_i32, Direction::Down);
        assert!(down.one.abs_diff(down.two) <= 7, "{down:?}");
    }

    #[test]
    fn a_strained_desk_gets_as_slow_as_the_user_wants() {
        for strain in [Strain::Excess, Strain::Full, Strain::None, Strain::Spare] {
            let mut pace = Pace::new(&PACING, Direction::Up, Steps::new(9_000), PACING.cruise);
            let positions = Legs::both(Steps::new(1_000));
            let speed = |now: &mut Pace, load, count: usize| {
                repeat_with(|| now.step(&PACING, positions, load)).take(count).last().map(|speeds| speeds.one.get())
            };
            assert_eq!(speed(&mut pace, Strain::None, 100), Some(600_i32), "full speed");
            assert!(pace.limit(&PACING, Speed::new(200)), "another speed");
            assert!(!pace.limit(&PACING, Speed::new(200)), "the same one");
            assert!(speed(&mut pace, strain, 100).is_some_and(|now| now <= 200_i32), "{strain:?}");
        }
    }

    #[test]
    fn a_strained_desk_gets_slower_until_it_has_a_spare() {
        let mut pace = Pace::new(&PACING, Direction::Up, Steps::new(9_000), PACING.cruise);
        let positions = Legs::both(Steps::new(1_000));
        let mut speed = |strain, count: usize| {
            repeat_with(|| pace.step(&PACING, positions, strain)).take(count).last().map(|speeds| speeds.one.get())
        };
        assert_eq!(speed(Strain::None, 10), Some(210_i32), "it speeds up");
        assert_eq!(speed(Strain::Full, 10), Some(210_i32), "it waits");
        assert_eq!(speed(Strain::Loaded, 10), Some(250_i32), "it speeds up slowly");
        assert_eq!(speed(Strain::Excess, 9), Some(160_i32), "it slows down");
        assert_eq!(speed(Strain::None, 50), Some(160_i32), "and stays there");
        assert_eq!(speed(Strain::Spare, 99), Some(160_i32), "not at once");
        assert!(speed(Strain::Spare, 20).is_some_and(|now| now > 160_i32), "after 2 s it gets faster");
        assert_eq!(speed(Strain::Spare, 200), Some(600_i32), "up to the full speed");
        assert_eq!(speed(Strain::Excess, 100), Some(100_i32), "not below the lowest speed");
    }
}
