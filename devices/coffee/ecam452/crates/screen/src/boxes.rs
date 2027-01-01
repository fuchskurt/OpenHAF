//! Parts of a picture that differ from the one before.

use crate::scene::{Scene, Shape};
use ecam_pictures::{
    album::Album,
    layer::{Lens, Window},
};

/// Most boxes. More of them would cost more than the points between them.
const ROOM: usize = 8;

/// Points that a further box costs beside its own ones.
const COST: u32 = 1_500;

/// Boxes that do not overlap.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Boxes([Option<Window>; ROOM]);

impl Boxes {
    /// Add a box. It becomes one with each that is so near that both together
    /// have hardly more points.
    #[inline]
    pub fn add(&mut self, window: Window) {
        let mut own = window;
        loop {
            let near = self.0.iter_mut().find(|place| place.is_some_and(|other| is_near(other, own)));
            let Some(other) = near.and_then(Option::take) else { break };
            own = union(other, own);
        }
        if let Some(free) = self.0.iter_mut().find(|place| place.is_none()) {
            *free = Some(own);
            return;
        }
        // Without room the one grows that grows least. It can reach others
        // then.
        let least = self.0.iter_mut().min_by_key(|place| {
            place.map_or(u32::MAX, |other| points(union(other, own)).saturating_sub(points(other)))
        });
        if let Some(other) = least.and_then(Option::take) {
            self.add(union(other, own));
        }
    }

    /// Whether two boxes have a point in common.
    #[inline]
    #[must_use = "the boxes are only compared"]
    pub const fn do_overlap(one: Window, other: Window) -> bool {
        let ([left, top, right, bottom], [x0, y0, x1, y1]) = (edges(one), edges(other));
        left < x1 && x0 < right && top < y1 && y0 < bottom
    }

    /// Get the boxes.
    #[inline]
    pub fn iter(&self) -> impl Iterator<Item = Window> { self.0.into_iter().flatten() }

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

/// Get what differs between the scene `before` and the `next` one.
#[inline]
#[must_use = "the boxes have to be drawn"]
pub fn changes(before: &Scene, next: &Scene, album: Option<&Album<'_>>) -> Boxes {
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
    let mut boxes = Boxes::default();
    let mut add = |shape: &Shape| shape.bounds(album).into_iter().for_each(|area| boxes.add(area.into()));
    if old.len() == new.len() {
        for (one, other) in old.iter().zip(new).filter(|&(one, other)| one != other) {
            add(one);
            add(other);
        }
    } else {
        old.iter().chain(new).for_each(add);
    }
    if boxes.iter().next().is_some() {
        // What is behind a lens is not at its usual place.
        let scaled = lenses(before).chain(lenses(next));
        scaled.filter_map(|own| Shape::Lens(own).bounds(album)).for_each(|area| boxes.add(area.into()));
    }
    boxes
}

/// Get the distances of the edges of a box: left, top, right and bottom.
const fn edges(Window { from: [x, y], size: [width, height] }: Window) -> [u16; 4] {
    [x, y, x.saturating_add(width), y.saturating_add(height)]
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

/// Get the smallest box around two others.
fn union(one: Window, other: Window) -> Window {
    let ([left, top, right, bottom], [x0, y0, x1, y1]) = (edges(one), edges(other));
    let (x, y) = (left.min(x0), top.min(y0));
    Window { from: [x, y], size: [right.max(x1).saturating_sub(x), bottom.max(y1).saturating_sub(y)] }
}

#[cfg(test)]
mod tests {
    use super::{Boxes, points};
    use alloc::vec::Vec;
    use core::iter;
    use ecam_pictures::layer::Window;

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
        assert!(boxes.iter().eq([window(0, 0, 400, 100)]), "one that joins both: {boxes:?}");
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
