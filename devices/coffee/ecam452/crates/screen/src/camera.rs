//! Camera of the films: it stands before the vessel, or goes through the front
//! of the machine to what works inside. All films have their place in the room
//! of the machine, so a change of the film is one movement.

use ecam_model::time::Millis;
use ecam_pictures::layer::{Lens, Scaled, Window};

/// Parts of a way, and of a power of two.
const ONE: i32 = 4_096;

/// Time in ms from the vessel into the machine, from a film inside to another
/// one, and least time of a movement.
const TIMES: [u32; 3] = [800, 640, 420];

/// Time in ms for which a step has to last before the camera follows it.
const HOLD: u32 = 100;

/// Point of the display that the camera looks at, in points.
const MIDDLE: [i32; 2] = [352, 160];

/// Share of the way inwards from which on the inside is seen.
const OPEN: i32 = 2_050;

/// Shares of the way inwards between which the front of the machine appears and
/// between which it vanishes.
const FRONT: [[i32; 2]; 2] = [[120, 1_250], [2_150, 3_400]];

/// Shares of the way inwards between which the vessel vanishes.
const AWAY: [i32; 2] = [1_600, 2_300];

/// Share of the way inwards from which on the inside hides what is before it.
const WHOLE: i32 = 2_950;

/// Share of the way inwards up to which streams and rings vanish.
const CALM: i32 = 500;

/// Share of the way inwards up to which steam vanishes.
const NEAR: i32 = 100;

/// Size of the picture behind the vessel, in the middle of the way and inside,
/// as powers of two of its usual size.
const SIZES: [i32; 3] = [3_219, -2_115, 2_830];

/// Point of the front in the middle of the display before the vessel, in the
/// middle of the way and inside, in 1/16 of a point.
const POINTS: [[i32; 2]; 3] = [[6_475, 3_213], [5_200, 2_537], [6_160, 2_080]];

/// Distance in points between two films inside that are above each other.
const ABOVE: i32 = 250;

/// Share of a way at its begin and at its end that the camera goes slowly.
const SLOW: i32 = 180;

/// Power of two by which a film grows that the camera goes through.
const THROUGH: i32 = 2_000;

/// Least opacity that is seen.
const SEEN: u8 = 8;

/// What the camera looks at.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Spot {
    /// Bowl for a rinse.
    Bowl,
    /// Heating coil.
    Coil,
    /// Grinder.
    Mill,
    /// Brew unit.
    Unit,
    /// Vessel of a drink.
    Vessel,
}

impl Spot {
    /// Get its place inside the machine, `None` if it stands before it.
    const fn inside(self) -> Option<[i32; 2]> {
        match self {
            Self::Bowl | Self::Vessel => None,
            Self::Coil => Some([ONE, 0]),
            Self::Mill => Some([0, ONE]),
            Self::Unit => Some([0, 0]),
        }
    }
}

/// Place of the camera: the way inwards, and there the way to the back and up,
/// each [`ONE`] for the whole of it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Place([i32; 3]);

impl Place {
    /// Get the most opacity of streams and rings, and of steam. The streams of
    /// a film begin at the upper edge of the display, which is seen from far
    /// away.
    pub fn calm(self) -> [u8; 2] {
        let Self([inwards, ..]) = self;
        [CALM, NEAR].map(|end_of| 255_u8.saturating_sub(share(inwards, 0, end_of)))
    }

    /// Get the lens of a film, `None` if it is not seen.
    pub fn film(self, spot: Spot) -> Option<Lens> {
        let Self([inwards, back, up]) = self;
        let [outside, _, inside] = SIZES;
        let [near, _, far] = POINTS;
        let (size, [x, y]) = self.sight();
        // Size of the film and its middle as the front has them.
        let (own, [left, top], alpha, more) = match spot.inside() {
            None => (outside, near, 255_u8.saturating_sub(share(inwards, AWAY[0], AWAY[1])), [0_i32; 2]),
            Some([deep, high]) => {
                let (behind, above) = (back.saturating_sub(deep), high.saturating_sub(up));
                let [far_away, beside] = [behind, above].map(|way| ONE.saturating_sub(way.saturating_abs()));
                let seen = share(far_away, 1_400, 2_700).min(share(beside, 700, 2_900));
                let alpha = seen.min(share(inwards, OPEN, WHOLE));
                (inside, far, alpha, [behind, above])
            },
        };
        let [behind, above] = more;
        let depth = behind.saturating_mul(THROUGH).wrapping_div(ONE);
        let scaled = power(curve(SIZES, inwards).saturating_add(depth).saturating_sub(own));
        let way = [left.saturating_sub(x), top.saturating_sub(y)].map(|point| part(point, size));
        let [right, down] = way;
        let fall = part(above.saturating_mul(ABOVE).saturating_mul(16).wrapping_div(ONE), scaled);
        let at = [(MIDDLE[0], right), (MIDDLE[1], down.saturating_sub(fall))].map(|(middle, shift)| {
            let whole = middle.saturating_mul(16);
            whole.saturating_add(shift).saturating_sub(part(whole, scaled))
        });
        let soft = share(behind.saturating_abs().max(ONE.saturating_sub(inwards)), 0, 1_000);
        let is_inside = spot.inside().is_some();
        (alpha >= SEEN)
            .then(|| Lens { is_quick: self.is_far(), ..lens(alpha, at, scaled, if is_inside { soft } else { 0 }) })
    }

    /// Get the lens of the front of the machine, `None` if it is not seen.
    pub fn front(self) -> Option<Lens> {
        let Self([inwards, ..]) = self;
        let [[begin, full], [open, gone]] = FRONT;
        let alpha = share(inwards, begin, full).min(255_u8.saturating_sub(share(inwards, open, gone)));
        let (size, [x, y]) = self.sight();
        let [left, top] = MIDDLE;
        let at = [(left, x), (top, y)].map(|(middle, point)| {
            middle.saturating_mul(16).saturating_sub(point.saturating_mul(size).wrapping_div(ONE))
        });
        (alpha >= SEEN).then(|| Lens { is_quick: self.is_far(), ..lens(alpha, at, size, u8::MAX) })
    }

    /// Whether it is not near to a place at which it stops, and so it moves.
    fn is_far(self) -> bool {
        let Self(all) = self;
        all.into_iter().any(|own| (SLOW..ONE.saturating_sub(SLOW)).contains(&own))
    }

    /// Get the size of the front and its point in the middle of the display in
    /// 1/16 of a point.
    fn sight(self) -> (i32, [i32; 2]) {
        let Self([inwards, ..]) = self;
        let [[x0, y0], [x1, y1], [x2, y2]] = POINTS;
        (power(curve(SIZES, inwards)), [curve([x0, x1, x2], inwards), curve([y0, y1, y2], inwards)])
    }
}

/// Movement to a film, which goes on from the place and with the speed of the
/// one before.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Camera {
    /// First place.
    from:  Place,
    /// What it looks at in the end, `None` before the first film.
    goal:  Option<Spot>,
    /// Another film and the time of its first step.
    next:  Option<(Spot, Millis)>,
    /// What is before the machine.
    outer: Spot,
    /// Time of the begin.
    since: Millis,
    /// Way at its begin for the whole time of the movement.
    speed: [i32; 3],
    /// Time in ms.
    time:  u32,
}

impl Camera {
    /// There was no film.
    pub const NONE: Self = Self {
        from:  Place([0_i32; 3]),
        goal:  None,
        next:  None,
        outer: Spot::Vessel,
        since: Millis::START,
        speed: [0_i32; 3],
        time:  0,
    };

    /// Follow the film of the present step. The first one has no movement, and
    /// another one takes its place as long as it is short.
    pub fn follow(&mut self, now: Millis, spot: Spot) {
        let begin = if self.goal.is_some() { self.since } else { now };
        let is_new = self.time == 0 && now.since(begin) < HOLD;
        let Some(goal) = self.goal.filter(|&own| own == spot || !is_new) else {
            *self = Self { from: end(spot, [0_i32; 3]), goal: Some(spot), since: begin, ..Self::NONE };
            self.leave_to(spot);
            return;
        };
        if goal == spot {
            self.next = None;
            return;
        }
        let since = self.next.filter(|&(own, _)| own == spot).map_or(now, |(_, since)| since);
        self.next = Some((spot, since));
        if now.since(since) < HOLD {
            return;
        }
        let (Place(mut from), mut speed) = self.state(now);
        // Nobody sees the inside from here, so it can turn there.
        if from[0] < OPEN {
            let Place([_, back, up]) = end(spot, from);
            from = [from[0], back, up];
            speed = [speed[0], 0_i32, 0_i32];
        }
        let Place(to) = end(spot, from);
        let [whole, inner, least] = TIMES;
        let times = from.into_iter().zip(to).zip([whole, inner, inner]).map(|((one, next), all)| {
            one.abs_diff(next).saturating_mul(all).checked_div(ONE.unsigned_abs()).unwrap_or(all)
        });
        let time = times.fold(least, Ord::max);
        // The same speed for another time.
        let scaled = speed.map(|own| own.saturating_mul(time.saturating_cast()).wrapping_div(1_000));
        *self = Self { from: Place(from), goal: Some(spot), next: None, since: now, speed: scaled, time, ..*self };
        self.leave_to(spot);
    }

    /// Get what it looks at in the end.
    pub const fn goal(&self) -> Option<Spot> { self.goal }

    /// Keep what is before the machine.
    const fn leave_to(&mut self, spot: Spot) {
        if spot.inside().is_none() {
            self.outer = spot;
        }
    }

    /// Get what is before the machine.
    pub const fn outer(&self) -> Spot { self.outer }

    /// Get its place while it moves, `None` at rest.
    pub fn place(&self, now: Millis) -> Option<Place> { (now.since(self.since) < self.time).then(|| self.state(now).0) }

    /// Get its place and its speed for a second.
    fn state(&self, now: Millis) -> (Place, [i32; 3]) {
        let Place(from) = self.from;
        let Some(Place(to)) = self.goal.map(|spot| end(spot, from)) else { return (self.from, [0; 3]) };
        let at = now.since(self.since).saturating_mul(ONE.unsigned_abs()).checked_div(self.time);
        let time = at.unwrap_or(ONE.unsigned_abs()).min(ONE.unsigned_abs()).saturating_cast::<i32>();
        let mut all = from.into_iter().zip(to).zip(self.speed).map(|((one, next), speed)| {
            let (place, passing) = glide(next.saturating_sub(one), speed, time);
            let whole: i32 = self.time.saturating_cast();
            let second = passing.saturating_mul(1_000).checked_div(whole).unwrap_or_default();
            (one.saturating_add(place), second)
        });
        let own = [(); 3].map(|()| all.next().unwrap_or_default());
        (Place(own.map(|(place, _)| place)), own.map(|(_, speed)| speed))
    }
}

/// Get a point of a curve that begins at the first number, ends at the last one
/// and bends to the one between.
fn curve([first, bend, last]: [i32; 3], way: i32) -> i32 {
    let rest = ONE.saturating_sub(way);
    let side = |one: i32, next: i32| part(one, rest).saturating_add(part(next, way));
    side(side(first, bend), side(bend, last))
}

/// Get the place in which the camera stands for a film. Before the machine it
/// keeps its place inside.
const fn end(spot: Spot, [_, back, up]: [i32; 3]) -> Place {
    match spot.inside() {
        None => Place([0, back, up]),
        Some([deep, high]) => Place([ONE, deep, high]),
    }
}

/// Get the way and the speed of a movement at a share of its time. It begins
/// with a `speed` and ends at rest after the `whole` way.
const fn glide(whole: i32, speed: i32, time: i32) -> (i32, i32) {
    let rest = ONE.saturating_sub(time);
    let (square, left) = (part(time, time), part(rest, rest));
    // 3 t^2 - 2 t^3, and t (1 - t)^2 for the speed.
    let soft = part(square, ONE.saturating_mul(3).saturating_sub(time.saturating_mul(2)));
    let way = part(whole, soft).saturating_add(part(speed, part(time, left)));
    let steep = part(time, rest).saturating_mul(6);
    let slowing = part(rest, ONE.saturating_sub(time.saturating_mul(3)));
    (way, part(whole, steep).saturating_add(part(speed, slowing)))
}

/// Create a lens without a group.
const fn lens(alpha: u8, place: [i32; 2], size: i32, soft: u8) -> Lens {
    Lens {
        alpha,
        area: Window { from: [0; 2], size: [0; 2] },
        count: 0,
        glow: None,
        is_quick: false,
        place,
        size: size.saturating_cast(),
        soft,
    }
}

/// Get a share of a number.
const fn part(number: i32, share: i32) -> i32 { number.saturating_mul(share).wrapping_div(ONE) }

/// Get a power of two, exact for whole ones.
const fn power(number: i32) -> i32 {
    let (whole, rest) = (number.div_euclid(ONE), number.rem_euclid(ONE));
    // At most 0.3 % less.
    let own = ONE.saturating_add(part(rest, 2_689_i32.saturating_add(part(rest, 1_407))));
    if whole < 0_i32 { own.wrapping_shr(whole.unsigned_abs()) } else { own.wrapping_shl(whole.unsigned_abs()) }
}

/// Get how far a number is between two others, 255 for the second one. It
/// begins and ends softly.
fn share(number: i32, from: i32, to: i32) -> u8 {
    let way = number.saturating_sub(from).saturating_mul(ONE).checked_div(to.saturating_sub(from));
    let (soft, _) = glide(255, 0, way.unwrap_or(ONE).clamp(0_i32, ONE));
    soft.saturating_cast()
}

const _: () = assert!(Scaled::FULL == 4_096, "a lens has the same parts");

#[cfg(test)]
mod tests {
    use super::{Camera, HOLD, ONE, Place, Spot, TIMES};
    use alloc::{format, vec::Vec};
    use ecam_model::time::Millis;
    use ecam_pictures::layer::{Lens, Scaled};

    /// All films.
    const ALL: [Spot; 5] = [Spot::Bowl, Spot::Coil, Spot::Mill, Spot::Unit, Spot::Vessel];

    /// Time between two looks in ms.
    const LOOK: u32 = 10;

    /// Let the camera follow a film for a `time` in ms, and get its places.
    fn follow(camera: &mut Camera, now: &mut Millis, spot: Spot, time: u32) -> Vec<Place> {
        (0..time)
            .step_by(LOOK.saturating_cast())
            .map(|_| {
                *now = now.after(LOOK);
                camera.follow(*now, spot);
                camera.state(*now).0
            })
            .collect()
    }

    /// Get the largest change between two places that follow each other.
    fn step(places: &[Place]) -> u32 {
        let steps = places.array_windows().flat_map(|&[Place(one), Place(next)]| {
            one.into_iter().zip(next).map(|(before, after)| before.abs_diff(after))
        });
        steps.max().unwrap_or_default()
    }

    #[test]
    fn the_first_film_is_there_at_once() {
        for spot in ALL {
            let mut camera = Camera::NONE;
            camera.follow(Millis::new(5_000), spot);
            assert_eq!(camera.place(Millis::new(5_000)), None, "{spot:?} without a movement");
            assert_eq!(camera.goal(), Some(spot), "{spot:?}");
        }
    }

    #[test]
    fn a_short_first_film_is_replaced() {
        let (mut camera, mut now) = (Camera::NONE, Millis::new(5_000));
        let _first = follow(&mut camera, &mut now, Spot::Unit, HOLD.strict_sub(LOOK));
        let _next = follow(&mut camera, &mut now, Spot::Mill, LOOK);
        assert_eq!((camera.goal(), camera.place(now)), (Some(Spot::Mill), None), "at once");
        let _later = follow(&mut camera, &mut now, Spot::Unit, 300);
        assert!(camera.goal() == Some(Spot::Unit) && camera.place(now).is_some(), "and then it moves");
    }

    #[test]
    fn a_film_at_rest_is_as_it_is_stored() {
        for spot in ALL {
            let (mut camera, mut now) = (Camera::NONE, Millis::new(5_000));
            for first in ALL {
                let _way = follow(&mut camera, &mut now, first, 1_500);
                let places = follow(&mut camera, &mut now, spot, 1_500);
                let found = places.last().and_then(|place| place.film(spot));
                let whole =
                    found.map(|lens| Lens { alpha: 255, place: [0_i32; 2], size: Scaled::FULL, soft: 0, ..lens });
                assert!(found.is_some() && found == whole, "{spot:?} after {first:?}: {found:?}");
                let others = ALL.into_iter().filter(|other| *other != spot && other.inside().is_some());
                for other in others {
                    assert_eq!(places.last().and_then(|place| place.film(other)), None, "{other:?} at {spot:?}");
                }
                assert_eq!(places.last().and_then(|place| place.front()), None, "no machine at {spot:?}");
            }
        }
    }

    #[test]
    fn it_begins_and_ends_softly_without_a_way_back() {
        for (from, to) in ALL.into_iter().flat_map(|from| ALL.map(|to| (from, to))) {
            let (mut camera, mut now) = (Camera::NONE, Millis::new(5_000));
            let _first = follow(&mut camera, &mut now, from, 100);
            let places = follow(&mut camera, &mut now, to, 1_500);
            let [whole, ..] = TIMES;
            assert_eq!(camera.place(now), None, "it rests after {from:?} to {to:?}");
            let lead = HOLD.wrapping_div(LOOK).strict_add(3).saturating_cast::<usize>();
            let end = whole.strict_add(HOLD).wrapping_div(LOOK).strict_sub(3).saturating_cast::<usize>();
            let ways: Vec<Place> = places.iter().map(|&Place([own, ..])| Place([own, 0_i32, 0_i32])).collect();
            assert!(step(&ways) < 100, "{from:?} to {to:?} in steps of {}", step(&ways));
            for part in [ways.get(..lead), ways.get(end..)] {
                assert!(step(part.unwrap_or_default()) < 20, "softly from {from:?} to {to:?}");
            }
            let inwards: Vec<i32> = places.iter().map(|&Place([own, ..])| own).collect();
            let is_steady = inwards.is_sorted() || inwards.iter().rev().is_sorted();
            assert!(is_steady, "one direction from {from:?} to {to:?}");
        }
    }

    #[test]
    fn a_change_on_the_way_has_no_jump() {
        for (from, to, last) in ALL
            .into_iter()
            .flat_map(|one| ALL.map(|two| (one, two)))
            .flat_map(|(one, two)| ALL.map(|three| (one, two, three)))
        {
            for time in (100..900).step_by(100) {
                let (mut camera, mut now) = (Camera::NONE, Millis::new(5_000));
                let mut places = follow(&mut camera, &mut now, from, 100);
                places.extend(follow(&mut camera, &mut now, to, time));
                places.extend(follow(&mut camera, &mut now, last, 1_500));
                let inwards: Vec<Place> = places.iter().map(|&Place([own, ..])| Place([own, 0_i32, 0_i32])).collect();
                let (most, name) = (step(&inwards), format!("{from:?}, {to:?}, {last:?} after {time} ms"));
                assert!(most < 130, "{most} for {name}");
                // Inside it turns at once only while nobody sees it.
                let is_seen =
                    |place: &Place| ALL.into_iter().any(|spot| spot.inside().is_some() && place.film(spot).is_some());
                let seen = places.array_windows().filter(|pair: &&[Place; 2]| pair.iter().all(is_seen));
                let largest = seen.map(|pair| step(pair)).max().unwrap_or_default();
                assert!(largest < 220, "{largest} for {name}");
            }
        }
    }

    #[test]
    fn a_short_step_does_not_move_it() {
        let (mut camera, mut now) = (Camera::NONE, Millis::new(5_000));
        let _first = follow(&mut camera, &mut now, Spot::Vessel, 500);
        for _ in 0..5_u8 {
            let places = follow(&mut camera, &mut now, Spot::Unit, HOLD.strict_sub(LOOK));
            assert_eq!(step(&places), 0, "it waits");
            let _back = follow(&mut camera, &mut now, Spot::Vessel, 200);
        }
        assert_eq!(camera.goal(), Some(Spot::Vessel), "nothing has changed");
    }

    #[test]
    fn the_front_fills_the_display_down_to_its_right_edge() {
        for inwards in (0_i32..=ONE).step_by(32) {
            let Some(lens) = Place([inwards, 0_i32, 0_i32]).front() else { continue };
            let [left, top] = lens.place;
            let [right, end] = [(left, 480_i32), (top, 320_i32)].map(|(from, length)| {
                from.strict_add(length.strict_mul(16).strict_mul(lens.size.into()).strict_div(ONE)).strict_div(16)
            });
            // A quarter of the opacity does not show its end.
            let is_full = top <= 16_i32 && end >= 319_i32 && right >= 480_i32;
            assert!(lens.alpha < 64 || is_full, "{top} to {end} and {right} at {inwards}");
        }
    }
}
