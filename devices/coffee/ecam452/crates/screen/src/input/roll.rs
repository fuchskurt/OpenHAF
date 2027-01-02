//! Movement of a page that follows the finger: it goes on with its speed and
//! comes to rest softly.

use ecam_model::time::Millis;

/// Parts of a point.
const FINE: i32 = 16;

/// Points that a finger has to move before the page follows it.
const SLACK: u16 = 12;

/// Points after which a slow finger turns to the next part, too.
const TURN: i32 = 60;

/// Time in ms in which most of the way to a part is done.
const SNAP: i32 = 110;

/// The same for a page that stops anywhere.
const COAST: i32 = 300;

/// Largest speed in points for each second.
const FASTEST: i32 = 4_000;

/// Direction in which a page moves.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Axis {
    /// From side to side.
    Across,
    /// Up and down.
    Down,
}

impl Axis {
    /// Get the coordinate of a place.
    const fn of(self, [x, y]: [u16; 2]) -> u16 {
        match self {
            Self::Across => x,
            Self::Down => y,
        }
    }
}

/// Room of a page.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Reach {
    /// Direction.
    pub axis: Axis,
    /// Farthest place in points.
    pub most: u16,
    /// Distance in points between two places at which it stops, 0 for
    /// everywhere.
    pub step: u16,
}

impl Reach {
    /// Room of a page that does not move.
    pub const NONE: Self = Self { axis: Axis::Across, most: 0, step: 0 };
}

/// Finger that holds the page.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Grip {
    /// First place of the finger.
    finger: [u16; 2],
    /// Whether the page follows it.
    moves:  bool,
    /// Place of the page then.
    place:  i32,
}

/// Place of a page, which grows to the right and down.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Roll {
    /// Place in 1/16 of a point.
    at:    i32,
    /// Place at which it comes to rest.
    goal:  i32,
    /// Finger.
    grip:  Option<Grip>,
    /// Last look.
    last:  Millis,
    /// Speed of the finger in points for each second.
    speed: i32,
}

impl Roll {
    /// Get the place in points.
    pub const fn at(&self) -> i32 { self.at.wrapping_shr(FINE.trailing_zeros()) }

    /// Follow a finger that holds the page. Returns whether the page moves with
    /// it.
    pub fn drag(&mut self, now: Millis, finger: [u16; 2], reach: Reach) -> bool {
        let Some(mut grip) = self.grip else { return false };
        let [from, to] = [grip.finger, finger].map(|place| reach.axis.of(place));
        if !grip.moves && (reach.most == 0 || from.abs_diff(to) < SLACK) {
            return false;
        }
        grip.moves = true;
        self.grip = Some(grip);
        let way = i32::from(from).saturating_sub(to.into()).saturating_mul(FINE);
        let free = grip.place.saturating_add(way);
        let edge = free.clamp(0_i32, i32::from(reach.most).saturating_mul(FINE));
        // Behind its end the page follows with a third of the way.
        let place = edge.saturating_add(free.saturating_sub(edge).checked_div(3_i32).unwrap_or_default());
        let time: i32 = now.since(self.last).max(1).saturating_cast();
        let passed = place.saturating_sub(self.at).saturating_mul(1_000).checked_div(time.saturating_mul(FINE));
        let speed = self.speed.saturating_add(passed.unwrap_or_default()).wrapping_shr(1);
        self.speed = speed.clamp(FASTEST.saturating_neg(), FASTEST);
        self.last = now;
        self.at = place;
        self.goal = place;
        true
    }

    /// Hold the page. Returns whether it has moved.
    pub const fn hold(&mut self, now: Millis, finger: [u16; 2]) -> bool {
        let has_moved = self.is_moving();
        self.goal = self.at;
        self.grip = Some(Grip { finger, moves: has_moved, place: self.at });
        self.last = now;
        self.speed = 0_i32;
        has_moved
    }

    /// Whether a finger moves the page.
    pub const fn is_held(&self) -> bool { matches!(self.grip, Some(Grip { moves: true, finger: _, place: _ })) }

    /// Whether it moves by itself.
    pub const fn is_moving(&self) -> bool { self.at != self.goal }

    /// Create a page at this place in points.
    pub const fn new(now: Millis, at: i32) -> Self {
        let place = at.saturating_mul(FINE);
        Self { at: place, goal: place, grip: None, last: now, speed: 0 }
    }

    /// Let the page go.
    pub fn release(&mut self, now: Millis, reach: Reach) {
        let Some(grip) = self.grip.take() else { return };
        // A finger that rests has no speed any more.
        if now.since(self.last) > 60 {
            self.speed = 0_i32;
        }
        self.last = now;
        let time = if reach.step == 0 { COAST } else { SNAP };
        let way = self.speed.saturating_mul(time).saturating_mul(FINE).checked_div(1_000_i32).unwrap_or_default();
        let most = i32::from(reach.most).saturating_mul(FINE);
        let free = self.at.saturating_add(way);
        let step = i32::from(reach.step).saturating_mul(FINE);
        let nearest = |place: i32| {
            let part = place.saturating_add(step.wrapping_shr(1)).checked_div(step).unwrap_or_default();
            part.saturating_mul(step)
        };
        let goal = if step == 0_i32 {
            free
        } else {
            let (begin, end) = (nearest(grip.place), nearest(free));
            let moved = self.at.saturating_sub(grip.place);
            let is_short = begin == end && grip.moves && moved.saturating_abs() >= TURN.saturating_mul(FINE);
            if is_short && moved.signum().saturating_mul(self.speed.signum()) >= 0_i32 {
                begin.saturating_add(step.saturating_mul(moved.signum()))
            } else {
                end
            }
        };
        self.goal = goal.clamp(0_i32, most);
        if !cfg!(feature = "surface") {
            self.at = self.goal;
        }
    }

    /// Go on.
    pub fn update(&mut self, now: Millis, reach: Reach) {
        if self.grip.is_some() {
            return;
        }
        let time: i32 = now.since(self.last).saturating_cast();
        self.last = now;
        self.goal = self.goal.clamp(0_i32, i32::from(reach.most).saturating_mul(FINE));
        let whole = if reach.step == 0 { COAST } else { SNAP };
        let rest = i64::from(self.at.saturating_sub(self.goal)).saturating_mul(whole.into());
        let left: i32 = rest.checked_div(whole.saturating_add(time).into()).unwrap_or_default().saturating_cast();
        self.at = if left.saturating_abs() < FINE { self.goal } else { self.goal.saturating_add(left) };
    }
}

#[cfg(test)]
#[cfg(feature = "surface")]
mod tests {
    use super::{Axis, Reach, Roll};
    use ecam_model::time::Millis;

    /// Room of three parts.
    const PARTS: Reach = Reach { axis: Axis::Across, most: 960, step: 480 };

    /// Swipe by `way` points in `time` ms from a place on. Returns the page
    /// after the finger has left.
    fn swipe(at: i32, way: i32, time: u32, reach: Reach) -> (Roll, Millis) {
        let mut roll = Roll::new(Millis::new(0), at);
        let mut now = Millis::new(100);
        assert!(!roll.hold(now, [240, 160]), "it rests");
        for step in 1_i32..=10_i32 {
            now = now.after(time.strict_div(10));
            let x = 240_i32.strict_sub(way.strict_mul(step).strict_div(10));
            let _follows = roll.drag(now, [x.saturating_cast(), 160], reach);
        }
        roll.release(now, reach);
        (roll, now)
    }

    /// Get the place at which a page comes to rest.
    fn rest((mut roll, mut now): (Roll, Millis), reach: Reach) -> i32 {
        for _ in 0..200_u8 {
            now = now.after(16);
            roll.update(now, reach);
        }
        assert!(!roll.is_moving(), "it rests");
        roll.at()
    }

    #[test]
    fn a_swipe_goes_to_the_next_part() {
        for (at, way, time, expected) in [
            (0_i32, 100_i32, 150, 480_i32),
            (480_i32, -100_i32, 150, 0_i32),
            (480_i32, 30_i32, 400, 480_i32),
            (480_i32, 80_i32, 800, 960_i32),
            (960_i32, 150_i32, 150, 960_i32),
            (0_i32, -150_i32, 150, 0_i32),
        ] {
            assert_eq!(rest(swipe(at, way, time, PARTS), PARTS), expected, "{way} points from {at} in {time} ms");
        }
    }

    #[test]
    fn it_goes_on_with_the_speed_of_the_finger() {
        let (mut roll, now) = swipe(0, 100, 100, PARTS);
        let before = roll.at();
        roll.update(now.after(16), PARTS);
        let passed = roll.at().strict_sub(before);
        assert!((10_i32..60_i32).contains(&passed), "{passed} points in 16 ms after about 1000 in a second");
    }

    #[test]
    fn a_touch_stops_it() {
        let (mut roll, now) = swipe(0, 200, 100, PARTS);
        roll.update(now.after(16), PARTS);
        let at = roll.at();
        assert!(roll.hold(now.after(20), [100, 100]), "it moved");
        roll.update(now.after(500), PARTS);
        assert_eq!(roll.at(), at, "it stays below the finger");
    }

    #[test]
    fn a_list_stops_anywhere_and_at_its_ends() {
        let list = Reach { axis: Axis::Across, most: 300, step: 0 };
        let place = rest(swipe(0, 50, 200, list), list);
        assert!((60_i32..250_i32).contains(&place), "{place}");
        assert_eq!(rest(swipe(200, 200, 100, list), list), 300_i32, "the end");
    }
}
