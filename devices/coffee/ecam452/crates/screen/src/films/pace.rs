//! Pictures for a second: each one of the display, or evenly every second one.

/// Time in µs of each picture that is left for the display and other tasks.
const REST: u32 = 2_600;

/// Pictures in which only one may take longer.
const SPAN: u8 = 100;

/// First pictures of a film, in which the page is drawn anew. All of a swipe is
/// in them. A few pictures decide here how it goes on.
const LEAD: u8 = 50;

/// Quick pictures one after the other that end the slow pace in the lead.
const SOME: u8 = 10;

/// The same later.
const MANY: u8 = 50;

/// What can be done if a picture takes too long.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Remedy {
    /// The next pictures draw less, see [`crate::films::turns::Turns`].
    Less,
    /// Only the slow pace is left.
    Wait,
}

/// Pace of a film.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Pace {
    /// Pictures of this span.
    count:   u8,
    /// Whether only every second picture is drawn.
    is_half: bool,
    /// First pictures that are left.
    lead:    u8,
    /// Longest time of this span in µs.
    longest: u32,
    /// Last pictures that had time to spare.
    quick:   u8,
    /// Pictures of this span that took too long.
    slow:    u8,
    /// Longest time of the last whole span in µs.
    worst:   u32,
}

impl Pace {
    /// Take the time in µs that a picture has needed, for a display with
    /// `hertz` pictures for a second. It is not slow while there is another
    /// `remedy`.
    #[inline]
    pub fn add(&mut self, time: u32, remedy: Remedy, hertz: u8) {
        let most = limit(hertz);
        let is_slow = time > most && remedy == Remedy::Wait;
        // Each picture has an eighth of the time to spare before the pace
        // changes, so that it does not change at once again.
        let spare = most.wrapping_shr(3);
        self.quick =
            if time <= most.saturating_sub(spare) || remedy == Remedy::Less { self.quick.saturating_add(1) } else { 0 };
        self.slow = self.slow.saturating_add(u8::from(is_slow));
        self.is_half |= self.slow > 1;
        if self.is_half && self.quick >= if self.lead > 0 { SOME } else { MANY } {
            (self.is_half, self.quick, self.slow) = (false, 0, 0);
        }
        if self.lead > 0 {
            self.lead = self.lead.saturating_sub(1);
            if self.lead == 0 {
                self.slow = 0;
            }
            return;
        }
        self.longest = self.longest.max(time);
        self.worst = self.worst.max(time);
        self.count = self.count.saturating_add(1);
        if self.count >= SPAN {
            (self.count, self.slow, self.worst, self.longest) = (0, 0, self.longest, 0);
        }
    }

    /// Get the pictures of the display for which a drawn one stays.
    #[inline]
    #[must_use = "the pictures are only counted"]
    pub const fn frames(self) -> u8 { if self.is_half { 2 } else { 1 } }

    /// Begin a film.
    #[inline]
    #[must_use = "the pace is only made"]
    pub const fn new() -> Self {
        Self { count: 0, is_half: false, lead: LEAD, longest: 0, quick: 0, slow: 0, worst: 0 }
    }

    /// Get the longest time of a picture in µs, `None` before one counts.
    #[inline]
    #[must_use = "the time is only read"]
    pub const fn worst(self) -> Option<u32> { if self.worst > 0 { Some(self.worst) } else { None } }
}

impl Default for Pace {
    #[inline]
    fn default() -> Self { Self::new() }
}

/// Get the time in µs that a picture may need for a display with `hertz`
/// pictures for a second.
#[inline]
#[must_use = "the limit is only computed"]
pub fn limit(hertz: u8) -> u32 { 1_000_000_u32.checked_div(hertz.into()).unwrap_or_default().saturating_sub(REST) }

#[cfg(test)]
mod tests {
    use super::{Pace, Remedy, limit};
    use crate::{draw::boxes::Changes, films::turns::Turns};
    use ecam_pictures::layer::Window;

    /// Take the same time this often.
    fn add(pace: &mut Pace, count: u16, time: u32, hertz: u8) {
        for _ in 0..count {
            pace.add(time, Remedy::Wait, hertz);
        }
    }

    #[test]
    fn a_slow_film_runs_evenly() {
        let mut pace = Pace::new();
        add(&mut pace, 50, 10_000, 60);
        assert_eq!((pace.frames(), pace.worst()), (1, None), "only the lead");
        for _ in 0..5_u8 {
            add(&mut pace, 1, 14_067, 60);
            add(&mut pace, 99, 14_066, 60);
            assert_eq!(pace.frames(), 1, "one of 100 may be slow");
        }
        add(&mut pace, 2, 20_000, 60);
        assert_eq!((pace.frames(), pace.worst()), (2, Some(20_000)), "two are too many");
        add(&mut pace, 300, 12_500, 60);
        assert_eq!(pace.frames(), 2, "it has no time to spare");
        add(&mut pace, 49, 12_000, 60);
        assert_eq!(pace.frames(), 2, "not long enough");
        add(&mut pace, 251, 12_000, 60);
        assert_eq!((pace.frames(), pace.worst()), (1, Some(12_000)), "now it has");
    }

    #[test]
    fn a_slow_swipe_runs_evenly() {
        let mut pace = Pace::new();
        add(&mut pace, 1, 30_000, 60);
        assert_eq!(pace.frames(), 1, "the page is drawn anew");
        for _ in 0..8_u8 {
            add(&mut pace, 1, 12_000, 60);
            add(&mut pace, 1, 16_000, 60);
            assert_eq!(pace.frames(), 2, "it does not change with each picture");
        }
        add(&mut pace, 10, 12_000, 60);
        assert_eq!(pace.frames(), 1, "quick ones");
    }

    /// Draw a film whose parts that are not calm have this number of `lines`,
    /// on a processor with 1 µs for so many points. Get the pictures of the
    /// second half that had the slow pace, and the longest time in it.
    fn play(lines: u16, points: u32) -> (u16, u32) {
        let mut changes = Changes::default();
        changes.quick.add(Window { from: [0, 0], size: [190, lines] });
        changes.calm.add(Window { from: [200, 60], size: [240, 260] });
        let (mut pace, mut turns) = (Pace::new(), Turns::new());
        let (mut slow, mut longest) = (0_u16, 0);
        for (number, part) in (0..600_u16).zip((0_u32..7).cycle()) {
            let (boxes, next) = turns.take(&changes);
            // Some columns take longer.
            let more = 100_u32.strict_add(part.strict_mul(4));
            let time = boxes.points().strict_mul(more).strict_div(points.strict_mul(100));
            turns = next.told(time, limit(60));
            pace.add(time, turns.remedy(), 60);
            if number >= 300 {
                slow = slow.strict_add(u16::from(pace.frames() > 1));
                longest = longest.max(time);
            }
        }
        (slow, longest)
    }

    #[test]
    fn a_film_that_can_draw_less_keeps_its_pace() {
        for points in 1..8 {
            let (slow, longest) = play(8, points);
            assert!(slow == 0 && longest < 16_667, "{slow} slow ones with {points}, at most {longest}");
        }
        assert_eq!(play(300, 1).0, 300, "there is always too much");
    }

    #[test]
    fn a_slower_display_has_more_time() {
        let mut pace = Pace::new();
        add(&mut pace, 200, 17_000, 51);
        assert_eq!(pace.frames(), 1, "19.6 ms for a picture");
    }
}
