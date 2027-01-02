//! What is drawn of a film whose changes take longer than a picture has time.

use crate::{
    draw::boxes::{Boxes, Changes, edges, union},
    films::pace::Remedy,
};

/// Points of a film that a picture has time for at first.
const USUAL: u32 = 18_000;

/// Fewest points for which each picture has time.
const LEAST: u32 = 6_000;

/// Points of the display.
const MOST: u32 = 153_600;

/// Points of something calm up to which a picture hardly gets quicker without
/// them.
const FEW: u32 = 1_500;

/// Columns between two places at which the turn of a film can end.
const STEP: usize = 8;

/// Turns of a film that is too large for the time of a picture.
///
/// Of what is calm each picture gets as many columns as it has time for, from
/// the left to the right, as the display itself shows one side after the other.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Turns {
    /// Pictures that get all of what is calm.
    count:   u32,
    /// Column at which the next picture goes on.
    from:    u16,
    /// Whether the last picture had much that is calm beside everything else.
    is_calm: bool,
    /// What waits for its turn.
    left:    Boxes,
    /// Points for which a picture has time.
    most:    u32,
}

impl Turns {
    /// Get what is drawn with a `calm` part, and the `next` turns with it.
    fn drawn(changes: &Changes, calm: &Boxes, next: Self) -> (Boxes, Self) {
        let all = changes.quick.with(calm);
        let is_calm = all.points().saturating_sub(changes.quick.points()) > FEW;
        (all, Self { is_calm, ..next })
    }

    /// Begin with the points that take about the time of a picture.
    #[inline]
    #[must_use = "the turns are only made"]
    pub fn new() -> Self { Self { count: 1, from: 0, is_calm: false, left: Boxes::default(), most: USUAL } }

    /// Get what can be done if the last picture took too long.
    #[inline]
    #[must_use = "the remedy is only told"]
    pub const fn remedy(&self) -> Remedy { if self.is_calm && self.most > LEAST { Remedy::Less } else { Remedy::Wait } }

    /// Get what is drawn now, and the turns when it is shown.
    #[inline]
    #[must_use = "the boxes have to be drawn"]
    pub fn take(&self, changes: &Changes) -> (Boxes, Self) {
        let calm = self.left.with(&changes.calm);
        let count = calm.points();
        let room = self.most.saturating_sub(changes.quick.points()).max(LEAST);
        let Some(around) = calm.iter().reduce(union).filter(|_| count > room) else {
            return Self::drawn(changes, &calm, Self { count: 1, left: Boxes::default(), ..*self });
        };
        // All pictures have as much of it.
        // nonzero: at least `LEAST`.
        let turns = count.div_ceil(room);
        let wanted = count.checked_div(turns).unwrap_or(count);
        let [first, _, end, _] = edges(around);
        let begin = if (first..end).contains(&self.from) { self.from } else { first };
        let stop = (begin..end).step_by(STEP).find(|&x| calm.cut(begin..x).points() >= wanted);
        // The last columns do not need a turn of their own.
        let until = stop.filter(|&x| calm.cut(x..end).points() >= wanted.wrapping_shr(2)).unwrap_or(end);
        let left = calm.cut(first..begin).with(&calm.cut(until..end));
        Self::drawn(changes, &calm.cut(begin..until), Self { count: turns, from: until, left, ..*self })
    }

    /// Learn from the `time` of a picture how many points fit into its `limit`.
    /// A quarter of it is to spare, as some columns take longer than others,
    /// also if there is a turn less.
    #[inline]
    #[must_use = "the turns are only made"]
    pub fn told(self, time: u32, limit: u32) -> Self {
        let wanted = limit.saturating_sub(limit.wrapping_shr(2));
        let longer = time.saturating_mul(self.count).checked_div(self.count.saturating_sub(1));
        let most = if !self.is_calm {
            self.most
        } else if time > wanted {
            self.most.saturating_sub(self.most.wrapping_shr(3))
        } else if longer.is_some_and(|all| all < wanted) {
            self.most.saturating_add(self.most.wrapping_shr(5))
        } else {
            self.most
        };
        Self { most: most.clamp(LEAST, MOST), ..self }
    }
}

impl Default for Turns {
    #[inline]
    fn default() -> Self { Self::new() }
}

#[cfg(test)]
mod tests {
    use super::{LEAST, Turns};
    use crate::draw::boxes::{Boxes, Changes};
    use ecam_pictures::layer::Window;

    /// Time in µs that a picture may take.
    const LIMIT: u32 = 14_000;

    /// Get changes with a stream before something calm.
    fn film() -> Changes {
        let mut own = Changes::default();
        own.quick.add(Window { from: [300, 0], size: [16, 200] });
        own.calm.add(Window { from: [200, 60], size: [240, 260] });
        own
    }

    /// Whether boxes have a point.
    fn has(boxes: &Boxes, from: [u16; 2]) -> bool { boxes.has(Window { from, size: [1, 1] }) }

    #[test]
    fn all_of_a_film_gets_its_turn() {
        let changes = film();
        let mut turns = Turns::new();
        let mut last = [0_u8; 480];
        for number in 1..60_u8 {
            let (boxes, next) = turns.take(&changes);
            assert!(has(&boxes, [308, 10]), "the stream is in each picture");
            assert!(boxes.points() < 30_000, "not too much at once: {}", boxes.points());
            for (x, seen) in (0_u16..).zip(&mut last) {
                if has(&boxes, [x, 300]) {
                    *seen = number;
                }
                let is_film = (200..440).contains(&x);
                assert!(!is_film || number.abs_diff(*seen) <= 6, "column {x} waits since {seen} at {number}");
            }
            turns = next;
        }
        // When nothing moves any more, the rest comes.
        for _ in 0..6_u8 {
            (_, turns) = turns.take(&Changes::default());
        }
        assert!(turns.take(&Changes::default()).0.is_empty(), "nothing is left");
    }

    #[test]
    fn a_small_film_is_drawn_at_once() {
        let mut changes = film();
        changes.calm = Boxes::default();
        changes.calm.add(Window { from: [290, 150], size: [60, 60] });
        let (boxes, next) = Turns::new().take(&changes);
        assert!(has(&boxes, [290, 150]) && has(&boxes, [349, 209]), "all of it");
        assert!(next.take(&Changes::default()).0.is_empty(), "nothing waits");
    }

    #[test]
    fn a_slow_picture_makes_the_next_ones_smaller() {
        let changes = film();
        let points = |turns: &Turns| turns.take(&changes).0.points();
        let mut turns = Turns::new();
        let first = points(&turns);
        for _ in 0..40_u8 {
            turns = turns.take(&changes).1.told(LIMIT, LIMIT);
        }
        assert!(points(&turns) < first, "less than {first}");
        assert!(points(&turns) >= LEAST.wrapping_shr(2), "but something");
        for _ in 0..200_u8 {
            turns = turns.take(&changes).1.told(LIMIT.wrapping_shr(2), LIMIT);
        }
        assert!(points(&turns) > first, "more than {first}");
    }
}
