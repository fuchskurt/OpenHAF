//! Gestures that begin at an edge of the display.

#[cfg(feature = "surface")]
use crate::screen::COMING;
use ecam_model::time::Millis;

/// Width in points of the edge in which a gesture begins.
const EDGE: u16 = 24;
/// Points that a finger has to move before it is a gesture.
const SLACK: u16 = 12;
/// Points after which the gesture does something.
const FAR: u16 = 70;
/// The same for a quick finger.
const NEAR: u16 = 30;
/// Most time in ms of a quick gesture.
const QUICK: u32 = 250;
/// Last column and last line of the display.
const LAST: [u16; 2] = [479, 319];

/// Way in points of a page that comes.
#[cfg(feature = "surface")]
const ARRIVAL: i32 = 36;

/// Edge of the display.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edge {
    /// Below.
    Bottom,
    /// At the left.
    Left,
    /// At the right.
    Right,
    /// Above.
    Top,
}

impl Edge {
    /// Get the edge at which a gesture from the `first` place has begun, `None`
    /// if it is none or not one yet.
    pub fn begun(first: [u16; 2], place: [u16; 2]) -> Option<Self> {
        let [from_x, from_y] = first;
        let [to_x, to_y] = place;
        let [last_x, last_y] = LAST;
        let edge = if to_x.abs_diff(from_x) >= to_y.abs_diff(from_y) {
            if to_x > from_x { (from_x < EDGE).then_some(Self::Left) } else { near(from_x, last_x, Self::Right) }
        } else if to_y > from_y {
            (from_y < EDGE).then_some(Self::Top)
        } else {
            near(from_y, last_y, Self::Bottom)
        };
        edge.filter(|own| own.way(first, place) >= SLACK)
    }

    /// Whether a gesture counts that ends now.
    pub const fn counts(self, first: [u16; 2], place: [u16; 2], begun: Millis, now: Millis) -> bool {
        let way = self.way(first, place);
        way >= FAR || way >= NEAR && now.since(begun) <= QUICK
    }

    /// Get the points to the right and down by which a page is moved that goes
    /// `way` points away from this edge.
    #[cfg(feature = "surface")]
    pub const fn moved(self, way: i16) -> [i16; 2] {
        match self {
            Self::Bottom => [0, way.saturating_neg()],
            Self::Left => [way, 0],
            Self::Right => [way.saturating_neg(), 0],
            Self::Top => [0, way],
        }
    }

    /// Get the points that a finger has gone away from this edge.
    pub const fn way(self, [from_x, from_y]: [u16; 2], [to_x, to_y]: [u16; 2]) -> u16 {
        match self {
            Self::Bottom => from_y.saturating_sub(to_y),
            Self::Left => to_x.saturating_sub(from_x),
            Self::Right => from_x.saturating_sub(to_x),
            Self::Top => to_y.saturating_sub(from_y),
        }
    }
}

/// Movement of a page that comes, or springs back after a gesture.
#[cfg(feature = "surface")]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Motion {
    /// Points to the right and down from which it springs back.
    from:  [i16; 2],
    /// Side from which it comes.
    side:  Edge,
    /// Time at which the finger has let it go.
    since: Millis,
}

#[cfg(feature = "surface")]
impl Motion {
    /// Let the page come from this side.
    pub const fn come(&mut self, side: Edge) { self.side = side; }

    /// Whether the page springs back.
    pub fn is_springing(&self, now: Millis) -> bool { self.from != [0; 2] && now < self.since.after(COMING) }

    /// Create without a gesture.
    pub const fn new(now: Millis) -> Self { Self { from: [0; 2], side: Edge::Right, since: now } }

    /// Let the page spring back `from` these points.
    pub const fn spring(&mut self, now: Millis, from: [i16; 2]) {
        self.from = from;
        self.since = now;
    }

    /// Get the points to the right and down between the page and its place. Of
    /// a page that comes this `share` of 255 is there.
    pub fn way(&self, now: Millis, share: u8) -> [i16; 2] {
        if self.is_springing(now) {
            let rest: i64 = COMING.saturating_sub(now.since(self.since)).into();
            let part = |way: i16| i64::from(way).saturating_mul(rest).checked_div(COMING.into()).unwrap_or_default();
            return self.from.map(|way| part(way).saturating_cast());
        }
        let way = ARRIVAL.saturating_mul(u8::MAX.saturating_sub(share).into()).wrapping_shr(8);
        self.side.moved(way.saturating_cast()).map(i16::saturating_neg)
    }
}

/// Get the `edge` at the `last` point if a finger began beside it.
fn near(from: u16, last: u16, edge: Edge) -> Option<Edge> { (last.saturating_sub(from) < EDGE).then_some(edge) }

#[cfg(test)]
mod tests {
    use super::Edge;
    use ecam_model::time::Millis;

    #[test]
    fn a_gesture_begins_at_an_edge_and_goes_away_from_it() {
        for (first, place, edge) in [
            ([5, 160], [30, 165], Some(Edge::Left)),
            ([470, 160], [440, 150], Some(Edge::Right)),
            ([240, 315], [235, 290], Some(Edge::Bottom)),
            ([240, 5], [240, 40], Some(Edge::Top)),
            ([5, 160], [14, 160], None),
            ([40, 160], [140, 160], None),
            ([5, 160], [5, 100], None),
            ([240, 300], [240, 319], None),
            ([5, 315], [60, 300], Some(Edge::Left)),
            ([5, 315], [10, 250], Some(Edge::Bottom)),
        ] {
            assert_eq!(Edge::begun(first, place), edge, "{first:?} to {place:?}");
        }
    }

    #[test]
    fn a_short_gesture_counts_only_if_it_is_quick() {
        let begun = Millis::new(1_000);
        for (way, time, counts) in [(20, 100, false), (40, 200, true), (40, 600, false), (80, 2_000, true)] {
            let now = begun.after(time);
            assert_eq!(
                Edge::Left.counts([5, 160], [5_u16.strict_add(way), 160], begun, now),
                counts,
                "{way} in {time} ms"
            );
        }
    }
}
