//! Pictures for a second: each one of the display, or evenly every second one.

/// Time in µs that the drawing of a picture may take.
const LIMIT: u32 = 14_000;

/// Pictures in which only one may take longer.
const SPAN: u8 = 100;

/// Pace of a page.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Pace {
    /// Pictures of this span.
    count:   u8,
    /// Whether only every second picture is drawn.
    is_half: bool,
    /// Pictures of this span that took too long.
    slow:    u8,
    /// Longest time of a picture in µs.
    worst:   u32,
}

impl Pace {
    /// Take the time in µs that a picture has needed.
    pub fn add(&mut self, time: u32) {
        self.worst = self.worst.max(time);
        self.slow = self.slow.saturating_add(u8::from(time > LIMIT));
        self.is_half |= self.slow > 1;
        self.count = self.count.saturating_add(1);
        if self.count >= SPAN {
            self.count = 0;
            self.slow = 0;
        }
    }

    /// Get the pictures of the display for which a drawn one stays.
    pub const fn frames(self) -> u8 { if self.is_half { 2 } else { 1 } }

    /// Get the longest time of a picture in µs.
    pub const fn worst(self) -> u32 { self.worst }
}

#[cfg(test)]
mod tests {
    use super::Pace;

    #[test]
    fn a_slow_page_runs_evenly() {
        let mut pace = Pace::default();
        for _ in 0..5_u8 {
            pace.add(14_001);
            for _ in 1..100_u8 {
                pace.add(14_000);
            }
            assert_eq!(pace.frames(), 1, "one of 100 may be slow");
        }
        pace.add(20_000);
        pace.add(15_000);
        assert_eq!(pace.frames(), 2, "two are too many");
        for _ in 0..300_u16 {
            pace.add(1_000);
        }
        assert_eq!((pace.frames(), pace.worst()), (2, 20_000), "until the page is left");
    }
}
