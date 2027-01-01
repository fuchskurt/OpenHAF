//! Pictures for a second: each one of the display, or evenly every second one.

/// Time in µs of each picture that is left for the display and other tasks.
const REST: u32 = 2_600;

/// Pictures in which only one may take longer.
const SPAN: u8 = 100;

/// First pictures of a film, which do not count, as the page is drawn anew.
const LEAD: u8 = 50;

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
    /// Pictures of this span that took too long.
    slow:    u8,
    /// Longest time of the last whole span in µs.
    worst:   u32,
}

impl Pace {
    /// Take the time in µs that a picture has needed, for a display with
    /// `hertz` pictures for a second.
    pub fn add(&mut self, time: u32, hertz: u8) {
        if self.lead > 0 {
            self.lead = self.lead.saturating_sub(1);
            return;
        }
        let limit = 1_000_000_u32.checked_div(hertz.into()).unwrap_or_default().saturating_sub(REST);
        self.longest = self.longest.max(time);
        self.worst = self.worst.max(time);
        self.slow = self.slow.saturating_add(u8::from(time > limit));
        self.is_half |= self.slow > 1;
        self.count = self.count.saturating_add(1);
        if self.count >= SPAN {
            // With a quarter of the time to spare it does not change at once
            // again. nonzero: a constant.
            self.is_half &= self.longest > limit.wrapping_div(4).saturating_mul(3);
            (self.count, self.slow, self.worst, self.longest) = (0, 0, self.longest, 0);
        }
    }

    /// Get the pictures of the display for which a drawn one stays.
    pub const fn frames(self) -> u8 { if self.is_half { 2 } else { 1 } }

    /// Begin a film.
    pub const fn new() -> Self { Self { count: 0, is_half: false, lead: LEAD, longest: 0, slow: 0, worst: 0 } }

    /// Get the longest time of a picture in µs, `None` before one counts.
    pub const fn worst(self) -> Option<u32> { if self.worst > 0 { Some(self.worst) } else { None } }
}

#[cfg(test)]
mod tests {
    use super::Pace;

    /// Take the same time this often.
    fn add(pace: &mut Pace, count: u16, time: u32, hertz: u8) {
        for _ in 0..count {
            pace.add(time, hertz);
        }
    }

    #[test]
    fn a_slow_film_runs_evenly() {
        let mut pace = Pace::new();
        add(&mut pace, 50, 40_000, 60);
        assert_eq!((pace.frames(), pace.worst()), (1, None), "the page is drawn anew");
        for _ in 0..5_u8 {
            add(&mut pace, 1, 14_067, 60);
            add(&mut pace, 99, 14_066, 60);
            assert_eq!(pace.frames(), 1, "one of 100 may be slow");
        }
        add(&mut pace, 2, 20_000, 60);
        assert_eq!((pace.frames(), pace.worst()), (2, Some(20_000)), "two are too many");
        add(&mut pace, 300, 11_000, 60);
        assert_eq!(pace.frames(), 2, "it has no time to spare");
        add(&mut pace, 300, 10_000, 60);
        assert_eq!((pace.frames(), pace.worst()), (1, Some(10_000)), "now it has");
    }

    #[test]
    fn a_slower_display_has_more_time() {
        let mut pace = Pace::new();
        add(&mut pace, 200, 17_000, 51);
        assert_eq!(pace.frames(), 1, "19.6 ms for a picture");
    }
}
