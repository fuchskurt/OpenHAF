//! Parts of a picture that differ from the one before.

use crate::draw::scene::{Scene, Shape};
use core::ops::Range;
use ecam_pictures::{
    album::Album,
    layer::{Body, Ellipse, Layer, Lens, Paint, Window},
};

/// Most boxes. More of them would cost more than the points between them.
const ROOM: usize = 12;

/// Points that a further box costs beside its own ones.
const COST: u32 = 700;

/// Most points of a shape that is taken for the letter of a word.
const LETTER: u32 = 1_000;

/// Most parts that wait for their place in the boxes.
const WAITING: usize = 16;

/// Steps after which a part takes the next best place.
const STEPS: u8 = 64;

/// Boxes that do not overlap.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Boxes([Option<Window>; ROOM]);

impl Boxes {
    /// Add a box. It becomes one with each that is so near that both together
    /// have hardly more points. From one that overlaps it only the rest of it
    /// is added, if that has fewer points than a box around both.
    #[inline]
    pub fn add(&mut self, window: Window) {
        if points(window) == 0 || self.has(window) {
            return;
        }
        let mut waiting = alone(window);
        let mut steps = 0_u8;
        while let Some(own) = waiting.iter_mut().find_map(Option::take) {
            steps = steps.saturating_add(1);
            let known = *self;
            // A box around two that are only near must not reach a third one,
            // as it would be cut into both again.
            let is_free = |other: Window| {
                let all = union(other, own);
                Self::do_overlap(other, own)
                    || !known.iter().any(|third| third != other && Self::do_overlap(third, all))
            };
            let mut places = self.0.iter_mut();
            let found = places.find(|place| place.is_some_and(|other| is_near(other, own) && is_free(other)));
            let Some((place, other)) = found.and_then(|place| place.map(|other| (place, other))) else {
                self.put(own);
                continue;
            };
            let pieces = rest(own, other);
            let all = union(other, own);
            let apart = pieces
                .iter()
                .flatten()
                .fold(points(other), |sum, &piece| sum.saturating_add(points(piece)).saturating_add(COST));
            let has_room = waiting.iter().filter(|free| free.is_none()).count() >= pieces.len();
            if Self::do_overlap(own, other) && apart < points(all) && has_room && steps < STEPS {
                let free = waiting.iter_mut().filter(|free| free.is_none());
                free.zip(pieces.into_iter().flatten()).for_each(|(into, piece)| *into = Some(piece));
                continue;
            }
            *place = None;
            if let Some(into) = waiting.iter_mut().find(|free| free.is_none()) {
                *into = Some(all);
            }
        }
    }

    /// Get the parts of a `window` that are in none of them. With too many
    /// parts some of them can be in one.
    #[inline]
    #[must_use = "the parts are only computed"]
    pub fn beside(&self, window: Window) -> impl Iterator<Item = Window> {
        let mut parts = alone(window);
        for own in self.iter() {
            for number in 0..parts.len() {
                let Some(part) = parts.get(number).copied().flatten().filter(|&part| Self::do_overlap(part, own))
                else {
                    continue;
                };
                let pieces = rest(part, own);
                let free = parts.iter().filter(|place| place.is_none()).count();
                if free < pieces.len() {
                    continue;
                }
                if let Some(place) = parts.get_mut(number) {
                    *place = None;
                }
                let places = parts.iter_mut().filter(|place| place.is_none());
                places.zip(pieces.into_iter().flatten()).for_each(|(place, piece)| *place = Some(piece));
            }
        }
        parts.into_iter().flatten()
    }

    /// Get their parts between two columns.
    #[inline]
    #[must_use = "the boxes are only cut"]
    pub fn cut(&self, columns: Range<u16>) -> Self {
        let mut own = Self::default();
        for (into, window) in own.0.iter_mut().zip(self.iter()) {
            let [left, top, right, _] = edges(window);
            let (from, to) = (left.max(columns.start), right.min(columns.end));
            *into = (to > from).then(|| Window { from: [from, top], size: [to.saturating_sub(from), window.size[1]] });
        }
        own
    }

    /// Whether two boxes have a point in common.
    #[inline]
    #[must_use = "the boxes are only compared"]
    pub const fn do_overlap(one: Window, other: Window) -> bool {
        let ([left, top, right, bottom], [x0, y0, x1, y1]) = (edges(one), edges(other));
        left < x1 && x0 < right && top < y1 && y0 < bottom
    }

    /// Whether one of them has all of a `window`.
    #[inline]
    #[must_use = "the boxes are only compared"]
    pub fn has(&self, window: Window) -> bool { self.iter().any(|own| has(own, window)) }

    /// Whether there is none.
    #[inline]
    #[must_use = "the boxes are only counted"]
    pub fn is_empty(&self) -> bool { self.iter().next().is_none() }

    /// Get the boxes.
    #[inline]
    pub fn iter(&self) -> impl Iterator<Item = Window> { self.0.into_iter().flatten() }

    /// Get the number of their points.
    #[inline]
    #[must_use = "the points are only counted"]
    pub fn points(&self) -> u32 { self.iter().map(points).fold(0, u32::saturating_add) }

    /// Put a box that is near to no other one into a free place. Without one
    /// that grows which grows least, with all that it reaches.
    fn put(&mut self, window: Window) {
        let mut own = window;
        if let Some(free) = self.0.iter_mut().find(|place| place.is_none()) {
            *free = Some(own);
            return;
        }
        let least = self.0.iter_mut().min_by_key(|place| {
            place.map_or(u32::MAX, |other| points(union(other, own)).saturating_sub(points(other)))
        });
        if let Some(other) = least.and_then(Option::take) {
            own = union(other, own);
        }
        while let Some(other) = self
            .0
            .iter_mut()
            .find(|place| place.is_some_and(|other| Self::do_overlap(other, own)))
            .and_then(Option::take)
        {
            own = union(other, own);
        }
        if let Some(free) = self.0.iter_mut().find(|place| place.is_none()) {
            *free = Some(own);
        }
    }

    /// Get these and the `others`.
    #[inline]
    #[must_use = "the boxes are only joined"]
    pub fn with(mut self, others: &Self) -> Self {
        for window in others.iter() {
            self.add(window);
        }
        self
    }
}

/// What differs between two scenes.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Changes {
    /// What moves slowly, as steam and the surface of a liquid. Nobody sees if
    /// it comes with the next picture.
    pub calm:  Boxes,
    /// Everything else.
    pub quick: Boxes,
}

impl Changes {
    /// Get all of them.
    #[inline]
    #[must_use = "the boxes have to be drawn"]
    pub fn all(&self) -> Boxes { self.quick.with(&self.calm) }

    /// Get what differs between the scene `before` and the `next` one.
    #[inline]
    #[must_use = "the boxes have to be drawn"]
    pub fn between(before: &Scene, next: &Scene, album: Option<&Album<'_>>) -> Self {
        let (mut old, mut new) = (before.shapes(), next.shapes());
        while let (Some((one, rest)), Some((other, others))) = (old.split_first(), new.split_first())
            && one == other
        {
            (old, new) = (rest, others);
        }
        while let (Some((one, rest)), Some((other, others))) = (old.split_last(), new.split_last())
            && one == other
        {
            (old, new) = (rest, others);
        }
        let mut own = Self::default();
        // Most shapes are the letters of a word. They become one box before it
        // gets its place.
        let mut word: Option<Window> = None;
        let mut add = |is_calm: bool, window: Window| {
            if is_calm {
                own.calm.add(window);
            } else if points(window) > LETTER {
                own.quick.add(window);
            } else if let Some(known) = word.filter(|&known| is_near(known, window)) {
                word = Some(union(known, window));
            } else if let Some(known) = word.replace(window) {
                own.quick.add(known);
            } else {
                // It is the first one.
            }
        };
        let bounds = |shape: &Shape| shape.bounds(album).map(Window::from);
        if old.len() == new.len() {
            for (one, other) in old.iter().zip(new).filter(|&(one, other)| one != other) {
                let parts = moved(one, other, album).unwrap_or_else(|| [bounds(one), bounds(other), None]);
                let is_slow = is_calm(other) || is_loop(one, other);
                parts.into_iter().flatten().for_each(|window| add(is_slow, window));
            }
        } else {
            old.iter().chain(new).for_each(|shape| {
                if let Some(window) = bounds(shape) {
                    add(is_calm(shape), window);
                }
            });
        }
        if let Some(known) = word {
            own.quick.add(known);
        }
        if !own.quick.is_empty() || !own.calm.is_empty() {
            // What is behind a lens is not at its usual place.
            for lens in lenses(before).chain(lenses(next)) {
                own = Self { calm: Boxes::default(), quick: own.all() };
                Shape::Lens(lens).bounds(album).into_iter().for_each(|area| own.quick.add(area.into()));
            }
        }
        own
    }
}

/// Get what changes if only the level of the content of a glass does, `None`
/// for other changes.
fn moved(before: &Shape, next: &Shape, album: Option<&Album<'_>>) -> Option<[Option<Window>; 3]> {
    let (&Shape::Body(one), &Shape::Body(other)) = (before, next) else { return None };
    if (Body { edge: other.edge, end: other.end, ..one }) != other {
        return None;
    }
    Some(risen(next.bounds(album)?.into(), one.feather, [one.edge, other.edge]))
}

/// Get what changes of a content in the box `all` between `both` edges, in
/// which it begins with a height of `feather`: the lines around both fronts,
/// and the columns at both sides that only the wider edge has.
fn risen(all: Window, feather: u8, both: [Ellipse; 2]) -> [Option<Window>; 3] {
    let [left, top, right, bottom] = edges(all).map(i32::from);
    let whole = |length: i32| length.wrapping_shr(4);
    // The front is highest at one of both sides.
    let high = both.map(|edge| {
        let ends = [left, right.saturating_sub(1)].map(|x| edge.front(x));
        ends.into_iter().map(|end| end.unwrap_or_else(|| whole(edge.middle[1].into()))).fold(i32::MAX, i32::min)
    });
    let front = both.map(|edge| i32::from(edge.middle[1]).saturating_add(edge.axes[1].into()));
    let first = high[0].min(high[1]).saturating_sub(1).clamp(top, bottom);
    let last =
        whole(front[0].max(front[1])).saturating_add(i32::from(feather.max(1))).saturating_add(3).clamp(first, bottom);
    let cut = |[x0, y0, x1, y1]: [i32; 4]| {
        (x1 > x0 && y1 > y0).then(|| Window {
            from: [x0, y0].map(i32::saturating_cast),
            size: [x1.saturating_sub(x0), y1.saturating_sub(y0)].map(i32::saturating_cast),
        })
    };
    // Ends of both edges at one side.
    let side = |end: fn(Ellipse) -> i32| {
        let ends = both.map(end);
        let [near, far] = [ends[0].min(ends[1]), ends[0].max(ends[1])];
        if near == far {
            return None;
        }
        let [x0, x1] = [whole(near).saturating_sub(1), whole(far).saturating_add(2)].map(|x| x.clamp(left, right));
        cut([x0, last, x1, bottom])
    };
    [
        cut([left, first, right, last]),
        side(|edge| i32::from(edge.middle[0]).saturating_sub(edge.axes[0].into())),
        side(|edge| i32::from(edge.middle[0]).saturating_add(edge.axes[0].into())),
    ]
}

/// Get room for the parts of a `window`, with all of it as the first one.
fn alone(window: Window) -> [Option<Window>; WAITING] {
    let mut parts = [None; WAITING];
    parts.iter_mut().take(1).for_each(|place| *place = Some(window));
    parts
}

/// Get the distances of the edges of a box: left, top, right and bottom.
pub(crate) const fn edges(Window { from: [x, y], size: [width, height] }: Window) -> [u16; 4] {
    [x, y, x.saturating_add(width), y.saturating_add(height)]
}

/// Whether a box has all of an `other` one.
const fn has(own: Window, other: Window) -> bool {
    let ([left, top, right, bottom], [x0, y0, x1, y1]) = (edges(own), edges(other));
    left <= x0 && top <= y0 && right >= x1 && bottom >= y1
}

/// Whether a shape moves so slowly that nobody sees if it comes with the next
/// picture.
const fn is_calm(shape: &Shape) -> bool {
    matches!(shape, Shape::Body(_) | Shape::Rings(_) | Shape::Steam(_) | Shape::Surface(_))
}

/// Whether only the picture of a mask in a loop is another one, as that of the
/// bubbles below a stream.
fn is_loop(before: &Shape, next: &Shape) -> bool {
    let (&Shape::Layer(one), &Shape::Layer(other)) = (before, next) else { return false };
    matches!(other.paint, Paint::Ink(_)) && Layer { frame: other.frame, ..one } == other
}

/// Whether two boxes overlap, or one box costs less than both.
fn is_near(one: Window, other: Window) -> bool {
    let apart = points(one).saturating_add(points(other)).saturating_add(COST);
    Boxes::do_overlap(one, other) || points(union(one, other)) <= apart
}

/// Get the lenses of a scene.
fn lenses(scene: &Scene) -> impl Iterator<Item = Lens> { scene.groups().filter_map(|group| group.lens) }

/// Get the number of points.
#[inline]
#[must_use = "the points are only counted"]
pub fn points(window: Window) -> u32 {
    let [width, height] = window.size.map(u32::from);
    width.saturating_mul(height)
}

/// Get the parts of a box that are beside an `other` one: left and right of it
/// with all lines, above and below it.
fn rest(own: Window, other: Window) -> [Option<Window>; 4] {
    let ([left, top, right, bottom], [x0, y0, x1, y1]) = (edges(own), edges(other));
    let (from, to) = (x0.clamp(left, right), x1.clamp(left, right));
    let part = |[from_x, from_y, to_x, to_y]: [u16; 4]| {
        (to_x > from_x && to_y > from_y).then(|| Window {
            from: [from_x, from_y],
            size: [to_x.saturating_sub(from_x), to_y.saturating_sub(from_y)],
        })
    };
    [
        part([left, top, from, bottom]),
        part([to, top, right, bottom]),
        part([from, top, to, y0.min(bottom)]),
        part([from, y1.max(top), to, bottom]),
    ]
}

/// Get the smallest box around two others.
pub(crate) fn union(one: Window, other: Window) -> Window {
    let ([left, top, right, bottom], [x0, y0, x1, y1]) = (edges(one), edges(other));
    let (x, y) = (left.min(x0), top.min(y0));
    Window { from: [x, y], size: [right.max(x1).saturating_sub(x), bottom.max(y1).saturating_sub(y)] }
}

#[cfg(test)]
mod tests {
    use super::{Boxes, points, risen};
    use alloc::vec::Vec;
    use core::iter;
    use ecam_pictures::layer::{Ellipse, Window};

    /// Get a box.
    const fn window(x: u16, y: u16, width: u16, height: u16) -> Window {
        Window { from: [x, y], size: [width, height] }
    }

    #[test]
    fn boxes_that_overlap_become_one() {
        let mut boxes = Boxes::default();
        boxes.add(window(0, 0, 100, 100));
        boxes.add(window(300, 0, 100, 100));
        assert_eq!(boxes.iter().count(), 2, "two apart");
        boxes.add(window(90, 50, 220, 10));
        let all = [window(0, 0, 100, 100), window(300, 0, 100, 100), window(100, 50, 200, 10)];
        assert!(boxes.iter().eq(all), "only what is between them: {boxes:?}");
        boxes.add(window(90, 0, 220, 98));
        assert!(boxes.iter().eq([window(0, 0, 400, 100)]), "one around all: {boxes:?}");
    }

    #[test]
    fn what_is_beside_the_boxes_has_no_point_of_them() {
        let mut boxes = Boxes::default();
        boxes.add(window(100, 0, 20, 200));
        boxes.add(window(300, 100, 50, 50));
        let all = window(50, 20, 400, 160);
        let parts: Vec<Window> = boxes.beside(all).collect();
        let count = parts.iter().copied().map(points).fold(0, u32::saturating_add);
        // All of it without 20 x 160 and 50 x 50 points.
        assert_eq!(count, 58_300, "{parts:?}");
        assert!(parts.iter().all(|&part| boxes.iter().all(|own| !Boxes::do_overlap(part, own))), "{parts:?}");
        assert_eq!(boxes.beside(window(302, 102, 10, 10)).count(), 0, "all of it is in one");
    }

    #[test]
    fn a_column_cuts_the_boxes() {
        let mut boxes = Boxes::default();
        boxes.add(window(0, 0, 100, 100));
        boxes.add(window(300, 0, 100, 100));
        assert!(boxes.cut(50..301).iter().eq([window(50, 0, 50, 100), window(300, 0, 1, 100)]), "both");
        assert!(boxes.cut(100..300).is_empty(), "between them");
    }

    #[test]
    fn a_level_that_rises_changes_only_its_edges() {
        let level = |down, half| Ellipse { axes: [half, 320], middle: [5_520, down] };
        let all = window(206, 84, 274, 236);
        let parts = risen(all, 1, [level(3_200, 1_600), level(3_190, 1_616)]);
        let mut boxes = Boxes::default();
        parts.into_iter().flatten().for_each(|part| boxes.add(part));
        assert!(boxes.has(window(300, 200, 90, 20)), "the front of both levels: {boxes:?}");
        assert!(boxes.has(window(244, 230, 1, 80)) && boxes.has(window(446, 230, 1, 80)), "their ends: {boxes:?}");
        assert!(!boxes.iter().any(|own| Boxes::do_overlap(own, window(300, 230, 90, 90))), "not below: {boxes:?}");
    }

    #[test]
    fn small_ones_beside_each_other_become_one() {
        let mut boxes = Boxes::default();
        for x in (0..200).step_by(20) {
            boxes.add(window(x, 10, 12, 20));
        }
        assert!(boxes.iter().eq([window(0, 10, 192, 20)]), "a word: {boxes:?}");
        let mut other = Boxes::default();
        other.add(window(0, 200, 192, 20));
        assert_eq!(boxes.with(&other).iter().count(), 2, "and the one of the picture before");
    }

    #[test]
    fn each_point_stays_covered_without_an_overlap() {
        let mut seed = 7_u32;
        let mut next = |most: u32| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            u16::try_from(seed.strict_shr(16).strict_rem(most)).unwrap_or_default()
        };
        for _ in 0..200_u8 {
            let all: Vec<Window> =
                iter::repeat_with(|| window(next(440), next(280), next(40).strict_add(1), next(40).strict_add(1)))
                    .take(30)
                    .collect();
            let mut boxes = Boxes::default();
            for own in &all {
                boxes.add(*own);
            }
            let has = |x: u16, y: u16| {
                let inside = boxes.iter().filter(|own| {
                    let [[left, top], [width, height]] = [own.from, own.size];
                    (left..left.strict_add(width)).contains(&x) && (top..top.strict_add(height)).contains(&y)
                });
                inside.count()
            };
            for own in &all {
                let [[x, y], [width, height]] = [own.from, own.size];
                for place in [(x, y), (x.strict_add(width).strict_sub(1), y.strict_add(height).strict_sub(1))] {
                    assert_eq!(has(place.0, place.1), 1, "{place:?} of {own:?} in {boxes:?}");
                }
            }
            let all_points = boxes.iter().map(points).fold(0, u32::saturating_add);
            assert!(all_points <= 153_600, "not more than the display");
        }
    }
}
