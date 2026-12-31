//! Speed regulator of a motor.

use deskshift_model::{
    command::Direction,
    time::{Moment, Span},
    units::{Duty, Speed, Steps},
};

/// Interval of the regulator and window of its measurement.
pub const INTERVAL: Span = Span::from_millis(20);

/// Intervals in which a leg gets most of the duty that has moved it before.
const PUSH: u16 = 3;

/// Parts of that duty, one for each interval of [`PUSH`] and one that is left
/// to the regulator, so that a lighter load does not jump.
const SHARES: u16 = PUSH.strict_add(1);

/// Parts of the duty that a standing leg gets until it moves.
const LIFTING: Gains = Gains { integral: 4, ratio: 0 };

/// Parts of the correction of what the [`Model`] does not know. A higher ratio
/// makes the movement softer.
const CORRECTION: Gains = Gains { integral: 3, ratio: 4 };

/// Intervals in which the speed of a leg follows most of a change of the wanted
/// one.
const LAG: i32 = 3;

/// Parts of a step per second in the speed that a leg can follow.
const FINE: i32 = 16;

/// Free ways after which a model counts fully.
const KNOWN: u8 = 4;

/// Unit of the slope of a model: the duty for this change of the speed in steps
/// per second.
const SLOPE: i32 = 256;

/// Least number of values of a leg at a speed that shows something.
const VALUES: i32 = 10;

/// Least difference of a high and a low speed in steps per second that shows
/// how the duty follows the speed.
const SPREAD: i32 = 50;

/// Correction of a known model that shows an obstacle. Another load needs less.
const FORCE: i32 = Duty::from_permille(225).get().strict_cast();

/// Intervals in a row with such a correction that show it.
const REPEATS: u8 = 2;

/// Sums of the speeds and duties of a leg on a way.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
struct Sum {
    /// Number of values.
    count: i32,
    /// Sum of the duties.
    duty:  i32,
    /// Sum of the speeds.
    speed: i32,
}

/// Duty that a leg needs for a speed in one direction, learned from free ways.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Model {
    /// Duty without a speed, for the load.
    pub offset: i32,
    /// Duty for a speed of 256 steps per second.
    pub slope:  i32,
    /// Free ways, of which four count fully.
    pub ways:   u8,
}

impl Model {
    /// Highest slope: twice the one at which the full duty is just enough for
    /// 600 steps per second.
    const STEEPEST: i32 = SLOPE.strict_mul(2).strict_mul(Duty::FULL.get().strict_cast()).strict_div(600);

    /// Keep the values within their ranges, whatever the flash has held.
    #[inline]
    #[must_use = "the model is only made"]
    pub fn bounded(self) -> Self {
        let full = Duty::FULL.get().into();
        Self {
            offset: self.offset.clamp(i32::saturating_neg(full), full),
            slope:  self.slope.clamp(0_i32, Self::STEEPEST),
            ways:   self.ways.min(KNOWN),
        }
    }

    /// Get the duty for a speed, as far as the model is known. It may exceed
    /// the full one, so that a desk that slows down gets less at once.
    fn duty(self, speed: Speed) -> i32 {
        let duty = self.slope.saturating_mul(speed.get()).div_euclid(SLOPE).saturating_add(self.offset);
        self.part(if duty < 0 { 0 } else { duty })
    }

    /// Whether the motor and not the load moves the leg at the `slowest` speed.
    /// Otherwise the duty does not follow the speed.
    #[inline]
    #[must_use = "the model does not count otherwise"]
    pub const fn is_driven(self, slowest: Speed) -> bool {
        let duty = self.slope.saturating_mul(slowest.get()).div_euclid(SLOPE).saturating_add(self.offset);
        self.ways == 0 || duty > 0_i32
    }

    /// Learn from a free way of the leg of a `regulator`.
    #[inline]
    #[optimize(size)]
    pub fn learn(&mut self, regulator: &Regulator) {
        let [slow, fast] = regulator.sums;
        if fast.count < VALUES {
            return;
        }
        let mean = |sum: i32, count: i32| sum.checked_div(count).unwrap_or(0_i32);
        let (speed, duty) = (mean(fast.speed, fast.count), mean(fast.duty, fast.count));
        let spread = speed.saturating_sub(mean(slow.speed, slow.count));
        if slow.count >= VALUES && spread >= SPREAD {
            let more = duty.saturating_sub(mean(slow.duty, slow.count));
            let slope = mean(more.saturating_mul(SLOPE), spread).clamp(0_i32, Self::STEEPEST);
            // The motor changes less than the load.
            let part = if self.ways == 0 { 1_i32 } else { 4_i32 };
            self.slope = self.slope.saturating_add(mean(slope.saturating_sub(self.slope), part));
        }
        if self.slope == 0_i32 {
            return;
        }
        let full = Duty::FULL.get().into();
        let offset = duty
            .saturating_sub(self.slope.saturating_mul(speed).div_euclid(SLOPE))
            .clamp(i32::saturating_neg(full), full);
        // Half of it, so that one way does not count too much.
        let part = if self.ways == 0 { 1_i32 } else { 2_i32 };
        self.offset = self.offset.saturating_add(mean(offset.saturating_sub(self.offset), part));
        self.ways = self.ways.saturating_add(1).min(KNOWN);
    }

    /// Get the part of a `value` for the ways that are known.
    fn part(self, value: i32) -> i32 { value.saturating_mul(self.ways.into()).div_euclid(KNOWN.into()) }
}

/// Parts of the duty for a difference of one step in an [`INTERVAL`], in parts
/// of 501 of the duty.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Gains {
    /// Part of the difference.
    integral: i32,
    /// Part of the change of the difference.
    ratio:    i32,
}

impl Gains {
    /// Parts of the duty for one part of [`Self::PARTS`], times 100.
    const DUTY: i32 = Duty::FULL.get().strict_cast::<i32>().strict_mul(100).strict_div(Self::PARTS);
    /// Parts of the full duty.
    const PARTS: i32 = 501;
    /// Speed of one step in an [`INTERVAL`] in steps per second, times 100.
    const STEP: i32 = 100_000_000_i32.strict_div(INTERVAL.micros().strict_cast());

    /// Get the change of the duty for a difference and the one before.
    const fn change(self, now: i32, before: i32) -> i32 {
        let Self { integral, ratio } = self;
        let sum = integral.saturating_mul(now).saturating_add(ratio.saturating_mul(now.saturating_sub(before)));
        sum.saturating_mul(Self::DUTY).div_euclid(Self::STEP)
    }
}

/// Regulator of a motor. It gives the duty that its [`Model`] knows for the
/// speed, and corrects it by the difference of the speed.
///
/// The speed has a sign, so that a leg that sinks against its motor gets more
/// duty.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Regulator {
    /// Duty.
    duty:   Duty,
    /// Time and position of the last change of the position.
    edge:   Option<(Moment, Steps)>,
    /// Last difference.
    error:  Option<i32>,
    /// Duty of the model.
    fed:    i32,
    /// Speed that the leg can follow, in parts of [`FINE`].
    lagged: i32,
    /// Change of the position up to which the speed is known.
    last:   Option<(Moment, Steps)>,
    /// Duty that has moved the leg.
    loose:  Option<Duty>,
    /// Relation of speed and duty.
    model:  Model,
    /// Intervals in a row with a correction that shows an obstacle.
    over:   u8,
    /// Duty that has moved it in the start before, and the intervals of this
    /// one.
    push:   (Duty, u16),
    /// Last speed.
    speed:  Speed,
    /// Intervals of the start, at most [`SHARES`].
    starts: u16,
    /// Values at a low and a high speed.
    sums:   [Sum; 2],
}

impl Regulator {
    /// Get the duty.
    #[inline]
    #[must_use = "the duty is only read"]
    pub const fn duty(&self) -> Duty { self.duty }

    /// Whether the leg needs much more than its known duty.
    #[inline]
    #[must_use = "the desk has to stop then"]
    pub const fn is_forced(&self) -> bool { self.over >= REPEATS }

    /// Get the duty that has moved the leg, `None` while it stands.
    #[inline]
    #[must_use = "the duty is only read"]
    pub const fn loose(&self) -> Option<Duty> { self.loose }

    /// Get the speed from the times of the steps, not from their number in an
    /// [`INTERVAL`], which is only 2 at the lowest speed.
    fn measure(&mut self, direction: Direction) {
        let (Some((from, before)), Some((to, after))) = (self.last, self.edge) else {
            self.last = self.edge;
            return;
        };
        if before == after {
            // It is slower than the slowest desk, so it needs more duty at
            // once.
            self.speed = Speed::new(0);
        } else {
            self.speed = Speed::between(direction, before, after, to.since(from));
            self.last = self.edge;
        }
    }

    /// Create a regulator for a leg that `push` has moved in the start before
    /// and whose relation of speed and duty is the `model`.
    #[inline]
    #[must_use = "the regulator is only made"]
    pub fn new(push: Duty, model: Model) -> Self { Self { model, push: (push, 0), ..Self::default() } }

    /// Note the last speed and the duty that has led to it, if the speed
    /// `target` is near the `slowest` one or at least two thirds of `cruise`.
    #[inline]
    pub fn note(&mut self, duty: Duty, target: Speed, [slowest, cruise]: [Speed; 2]) {
        let (own, most) = (target.get(), cruise.get());
        if self.loose.is_none() || duty == Duty::OFF || self.speed.get() <= 0_i32 {
            return;
        }
        let [ref mut slow, ref mut fast] = self.sums;
        let sum = if own.saturating_mul(3) >= most.saturating_mul(2) {
            fast
        } else if own <= most.div_euclid(6).saturating_add(slowest.get()) {
            slow
        } else {
            return;
        };
        sum.count = sum.count.saturating_add(1);
        sum.duty = sum.duty.saturating_add(duty.get().into());
        sum.speed = sum.speed.saturating_add(self.speed.get());
    }

    /// Get the least duty of the start.
    const fn pushed(&mut self) -> Duty {
        let (duty, count) = self.push;
        if count >= PUSH || self.loose.is_some() {
            return Duty::OFF;
        }
        let next = count.saturating_add(1);
        self.push = (duty, next);
        Duty::new(duty.get().div_euclid(SHARES).saturating_mul(next))
    }

    /// Get the time since the last step of the leg.
    #[inline]
    #[must_use = "the time is only read"]
    pub fn rest(&self, now: Moment) -> Span { self.edge.map_or(Span::ZERO, |(at, _)| now.since(at)) }

    /// Get the last speed.
    #[inline]
    #[must_use = "the speed is only read"]
    pub const fn speed(&self) -> Speed { self.speed }

    /// Take the `position` once in an [`INTERVAL`] and get the next duty for
    /// the speed `target` in `direction`, at most `most`.
    #[inline]
    pub fn step(&mut self, now: Moment, (direction, target): (Direction, Speed), position: Steps, most: Duty) -> Duty {
        self.watch(now, direction, position);
        self.measure(direction);
        // The known part of the duty is right only for a speed that the leg can
        // follow.
        let wanted = target.get();
        let gap = wanted.saturating_mul(FINE).saturating_sub(self.lagged);
        self.lagged = self.lagged.saturating_add(gap.div_euclid(LAG));
        let late = self.lagged.div_euclid(FINE).saturating_sub(wanted);
        let error = wanted.saturating_add(self.model.part(late)).saturating_sub(self.speed.get());
        let gains = if self.loose.is_none() { LIFTING } else { CORRECTION };
        let change = gains.change(error, self.error.replace(error).unwrap_or(error));
        self.starts = self.starts.saturating_add(1).min(SHARES);
        let fed = self.model.duty(target).saturating_mul(self.starts.into()).div_euclid(SHARES.into());
        let more = fed.saturating_sub(self.fed);
        self.fed = fed;
        let duty: i32 = self.duty.get().into();
        let next: u16 = duty.saturating_add(change).saturating_add(more).max(0_i32).saturating_cast();
        self.duty = Duty::new(next).max(self.pushed()).min(most);
        let extra = i32::from(self.duty.get()).saturating_sub(fed);
        let is_forced = self.model.ways >= KNOWN && self.loose.is_some() && extra > FORCE;
        self.over = if is_forced { self.over.saturating_add(1) } else { 0 };
        self.duty
    }

    /// Take the `position` of a frame. Only a step in `direction` shows that
    /// the duty has moved the leg, which may still run on after the last
    /// movement.
    #[inline]
    pub fn watch(&mut self, now: Moment, direction: Direction, position: Steps) {
        if self.edge.is_none_or(|(_, before)| before != position) {
            if self.loose.is_none() && self.edge.is_some_and(|(_, before)| before.way(direction, position) > 0) {
                self.loose = Some(self.duty);
            }
            self.edge = Some((now, position));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{INTERVAL, Model, Regulator};
    use deskshift_model::{
        command::Direction,
        time::{Moment, Span},
        units::{Duty, Speed, Steps},
    };

    #[test]
    fn a_standing_motor_gets_more_and_more_duty() {
        let mut regulator = Regulator::default();
        let mut now = Moment::START;
        let mut last = Duty::OFF;
        for step in 1_u16..=20 {
            now = now.after(INTERVAL);
            let duty = regulator.step(now, (Direction::Up, Speed::new(100)), Steps::REFERENCE, Duty::FULL);
            assert!(duty > last, "step {step}");
            last = duty;
        }
        // 8 parts of 501 in each step.
        assert!(last.get().abs_diff(Duty::from_permille(315).get()) < 25, "evenly: {last:?}");
        let limited =
            regulator.step(now.after(INTERVAL), (Direction::Up, Speed::new(100)), Steps::REFERENCE, Duty::new(50));
        assert_eq!(limited, Duty::new(50), "at most the limit");
    }

    #[test]
    fn a_start_begins_with_most_of_the_last_duty() {
        let mut regulator = Regulator::new(Duty::new(2_000), Model::default());
        let mut now = Moment::START;
        let mut duties = [0_u16; 4];
        for duty in &mut duties {
            now = now.after(INTERVAL);
            *duty = regulator.step(now, (Direction::Up, Speed::new(100)), Steps::REFERENCE, Duty::FULL).get();
        }
        let [first, second, third, fourth] = duties;
        assert_eq!((first, second, third), (500, 1_000, 1_500), "in three parts");
        assert!((1_501..1_600).contains(&fourth), "then the regulator: {fourth}");
        assert_eq!(regulator.loose(), None, "it stands");
        regulator.watch(now, Direction::Up, Steps::new(1));
        assert_eq!(regulator.loose(), Some(Duty::new(fourth)), "it moves");
    }

    /// Run a motor that reaches 10 steps per second for 50 of the duty, less
    /// this `load`, and get the regulator and the sum of the differences to
    /// the speed after the start.
    fn run(model: Model, load: impl Fn(u16) -> i32) -> (Regulator, i32) {
        let mut regulator = Regulator::new(Duty::OFF, model);
        let (mut now, mut place, mut off) = (Moment::START, 0_i32, 0_i32);
        for step in 0_u16..300 {
            now = now.after(INTERVAL);
            let position = Steps::new(place.strict_div(1_000));
            let speed = Speed::new(if step < 200 { 400_i32 } else { 100_i32 });
            let before = regulator.duty();
            let duty = regulator.step(now, (Direction::Up, speed), position, Duty::FULL);
            regulator.note(before, speed, [100_i32, 400_i32].map(Speed::new));
            if regulator.is_forced() {
                break;
            }
            if (10..60).contains(&step) {
                off = off.strict_add(regulator.speed().get().strict_sub(400).strict_abs());
            }
            let real = i32::from(duty.get()).strict_div(5).strict_sub(load(step)).max(0_i32);
            place = place.strict_add(real.strict_mul(20));
        }
        (regulator, off)
    }

    #[test]
    fn free_ways_show_the_duty_for_a_speed() {
        let mut model = Model::default();
        for _ in 0_u8..6 {
            let (regulator, _) = run(model, |_| 150_i32);
            assert!(!regulator.is_forced(), "free");
            model.learn(&regulator);
        }
        for (speed, duty) in [(100_i32, 1_250_i32), (400_i32, 2_750_i32)] {
            assert!(model.duty(Speed::new(speed)).abs_diff(duty) < 120, "{speed}: {model:?}");
        }
        let (_, before) = run(Model::default(), |_| 150_i32);
        let (_, after) = run(model, |_| 150_i32);
        assert!(after < before, "{after} instead of {before}");
        let (other, _) = run(model, |_| 210_i32);
        assert!(!other.is_forced(), "another load is no obstacle");
        let blocked = |step| if step < 100 { 150_i32 } else { 700_i32 };
        assert!(run(model, blocked).0.is_forced(), "an obstacle is one");
        assert!(!run(Model::default(), blocked).0.is_forced(), "but not without a lesson");
    }

    #[test]
    fn a_way_without_a_high_speed_shows_nothing() {
        let mut model = Model::default();
        model.learn(&Regulator::default());
        assert_eq!(model, Model::default(), "nothing was seen");
    }

    #[test]
    fn a_leg_that_sinks_gets_more_duty_than_one_that_stands() {
        let duty = |fall: i32| {
            let mut regulator = Regulator::default();
            let mut now = Moment::START;
            for step in 0_i32..10_i32 {
                now = now.after(INTERVAL);
                let position = Steps::new(step.strict_mul(fall).strict_neg());
                let _duty = regulator.step(now, (Direction::Up, Speed::new(300)), position, Duty::FULL);
            }
            regulator.duty()
        };
        assert!(duty(3_i32) > duty(0_i32), "the sign of the speed counts");
    }

    #[test]
    fn a_fast_motor_gets_none() {
        let mut regulator = Regulator::default();
        let mut now = Moment::START;
        for step in 0_i32..20_i32 {
            now = now.after(INTERVAL);
            let position = Steps::new(step.strict_mul(20));
            let _duty = regulator.step(now, (Direction::Up, Speed::new(300)), position, Duty::FULL);
        }
        assert_eq!((regulator.duty(), regulator.speed()), (Duty::OFF, Speed::new(1_000)), "20 steps in 20 ms");
    }

    #[test]
    fn a_slow_leg_has_an_exact_speed() {
        let mut regulator = Regulator::default();
        let mut seen = 0_i32;
        // A step in 7.4 ms, seen every 0.37 ms.
        for frame in 0_u32..2_000 {
            let now = Moment::START.after(Span::from_micros(frame.strict_mul(370)));
            let position = Steps::new(frame.strict_div(20).strict_cast());
            regulator.watch(now, Direction::Up, position);
            if frame.is_multiple_of(54) {
                let _duty = regulator.step(now, (Direction::Up, Speed::new(135)), position, Duty::FULL);
                if frame > 200 {
                    seen = regulator.speed().get();
                    assert!(seen.abs_diff(135) <= 3, "frame {frame}: {seen}");
                }
            }
        }
        let later = Moment::START.after(Span::from_millis(1_800));
        let _duty = regulator.step(later, (Direction::Up, Speed::new(135)), Steps::new(99), Duty::FULL);
        assert!(regulator.speed().get() < 10_i32, "it stands after {seen}");
    }
}
