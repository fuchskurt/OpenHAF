//! Moving mean of converter readings.

/// Number of readings, 0.5 s at the pace of the converter.
const COUNT: usize = 10;

/// Bad readings in a row after which there is no mean, as many as the guard
/// takes for a fault.
const BAD: u8 = 3;

/// Mean of the last good readings.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Mean {
    /// Bad readings in a row.
    bad:      u8,
    /// Readings since the start, at most [`COUNT`].
    count:    usize,
    /// Last readings, the newest first.
    readings: [u16; COUNT],
}

impl Mean {
    /// Add `reading`, `None` for a bad one, and get the mean of those that
    /// there are. The third bad one in a row removes them.
    #[inline]
    #[must_use = "the mean is needed"]
    pub fn add(&mut self, reading: Option<u16>) -> Option<u16> {
        if let Some(good) = reading {
            self.bad = 0;
            self.readings.rotate_right(1);
            let [ref mut newest, ..] = self.readings;
            *newest = good;
            self.count = self.count.saturating_add(1).min(COUNT);
        } else {
            self.bad = self.bad.saturating_add(1);
            if self.bad >= BAD {
                self.count = 0;
            }
        }
        let sum = self.readings.iter().take(self.count).fold(0_u32, |sum, &one| sum.saturating_add(one.into()));
        sum.checked_div(self.count.saturating_cast()).map(u32::saturating_cast)
    }
}

#[cfg(test)]
mod tests {
    use super::Mean;

    #[test]
    fn the_mean_follows_the_last_ten_readings() {
        let mut mean = Mean::default();
        assert_eq!(mean.add(None), None, "nothing yet");
        assert_eq!(mean.add(Some(800)), Some(800), "the first one");
        assert_eq!(mean.add(Some(811)), Some(805), "the mean of both, without its fraction");
        for _ in 0_u8..8 {
            assert!(mean.add(Some(811)).is_some_and(|value| (805..811).contains(&value)), "on its way");
        }
        assert_eq!(mean.add(Some(811)), Some(811), "the first one is gone");
    }

    #[test]
    fn single_bad_readings_do_not_change_the_mean() {
        let mut mean = Mean::default();
        for reading in [Some(600), None, None, Some(600), None, Some(600)] {
            assert_eq!(mean.add(reading), Some(600), "at most two in a row");
        }
        assert_eq!([(); 3].map(|()| mean.add(None)), [Some(600), Some(600), None], "the third one counts");
        assert_eq!(mean.add(Some(u16::MAX)), Some(u16::MAX), "a new start, without an overflow");
    }
}
