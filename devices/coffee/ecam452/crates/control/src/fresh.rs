//! Values that expire.

use ecam_model::time::Millis;

/// Time after which a value is stale, in milliseconds, as in the first
/// table of `docs/differences.md`.
const LIFETIME: u32 = 300;

/// Value that its source has to renew.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Fresh<T> {
    /// Value and its time, `None` before the first one.
    content: Option<(T, Millis)>,
}

impl<T: Copy + Default> Fresh<T> {
    /// Get the value, or the default if it is older than 300 ms.
    #[inline]
    #[must_use = "the value is only read"]
    pub fn get(&self, now: Millis) -> T {
        self.content.filter(|&(_, since)| now.since(since) <= LIFETIME).map_or_default(|(value, _)| value)
    }

    /// Create a value from `now`.
    #[inline]
    #[must_use = "the value is only made"]
    pub const fn new(now: Millis, value: T) -> Self { Self { content: Some((value, now)) } }
}

#[cfg(test)]
mod tests {
    use super::Fresh;
    use ecam_model::{demand::Demand, time::Millis};

    #[test]
    fn a_value_expires_after_300_ms() {
        let value = Fresh::new(Millis::new(1_000), 7_u8);
        assert_eq!(value.get(Millis::new(1_300)), 7, "still fresh");
        assert_eq!(value.get(Millis::new(1_301)), 0, "stale");
        assert_eq!(value.get(Millis::START), 7, "a clock that steps back");
        assert_eq!(Fresh::<Demand>::default().get(Millis::START), Demand::default(), "nothing demanded yet");
    }
}
